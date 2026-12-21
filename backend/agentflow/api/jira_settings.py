"""The Jira connection on the Settings page.

The token is write-only here: responses only say whether one is saved. On systems with a credential
store it is kept there, and saving moves a token written in config.json out of the file. A saved
token is never sent to, or kept for, a site other than the one it was saved for.
app/crates/core/src/api/jira_settings.rs is the same in Rust."""

from __future__ import annotations

import contextlib
import re
from dataclasses import dataclass

import httpx
from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field, ValidationError

from ..config import Config, JiraConfig
from ..secret_store import Credential, SecretError, jira_entry, saved_token, site_origin
from ..services.jira_client import JiraError, JiraService
from .config import _read_raw, _save_raw, system_info
from .deps import AppState, get_state

router = APIRouter(prefix="/api/config/jira", tags=["config"])

URL_PROBLEM = "Use an https:// Jira URL without credentials, query parameters or a fragment."
NEW_SITE = "Enter an API token for this Jira site. The saved token is only used with the site it was saved for."


class Connection(BaseModel):
    """Where to sign in, as typed. `api_token` is null to keep the saved token."""
    base_url: str | None = Field(alias="baseUrl")
    email: str | None
    api_token: str | None = Field(None, alias="apiToken")


class JiraSettings(Connection):
    enabled: bool
    auto_transition_status: str | None = Field(alias="autoTransitionStatus")
    auto_transition_from_statuses: list[str] = Field(alias="autoTransitionFromStatuses")
    pr_created_transition_status: str | None = Field(alias="prCreatedTransitionStatus")
    pr_created_transition_from_statuses: list[str] = Field(alias="prCreatedTransitionFromStatuses")


@dataclass
class Checked:
    """A checked Connection, with the saved token filled in."""
    base_url: str | None
    email: str | None
    token: str | None


def _clean(value: str | None) -> str | None:
    return (value or "").strip() or None


def _clean_list(values: list[str]) -> list[str]:
    return [value for value in map(_clean, values) if value]


def _checked_url(text: str) -> str:
    # Characters URL parsers disagree about could make the checked host differ from the one used.
    ambiguous = any(c == "\\" or c.isspace() or not c.isprintable() for c in text)
    try:
        url = httpx.URL(text)
    except (httpx.InvalidURL, ValueError) as exc:
        raise HTTPException(422, URL_PROBLEM) from exc
    if ambiguous or url.scheme != "https" or not url.host or url.userinfo or "?" in text or "#" in text:
        raise HTTPException(422, URL_PROBLEM)
    return text.rstrip("/")


def _validated(raw: dict, status: int) -> Config:
    try:
        return Config.model_validate(raw)
    except ValidationError as exc:
        # Not str(exc): it quotes the input, which can hold a token.
        problems = [f"{'.'.join(map(str, e['loc']))}: {e['msg']}" for e in exc.errors(include_input=False)]
        raise HTTPException(status, "\n".join(problems)) from None


def _saved_jira(state: AppState, raw: dict) -> JiraConfig:
    """The Jira section saved in config.json now, with its token from the credential store."""
    jira = _validated(raw, 400).jira
    if not jira.token:
        try:
            jira._stored_token = saved_token(state.secrets, state.config_file, jira.base_url)
        except SecretError as exc:
            raise HTTPException(500, str(exc)) from exc
    return jira


def _check(saved: JiraConfig, form: Connection) -> Checked:
    base_url = _clean(form.base_url)
    base_url = _checked_url(base_url) if base_url else None
    typed = _clean(form.api_token)
    if typed and not base_url:
        raise HTTPException(422, "Enter the Jira site URL.")
    site = site_origin(base_url)
    if not typed and saved.token and site and site != site_origin(saved.base_url):
        raise HTTPException(422, NEW_SITE)
    return Checked(base_url, _clean(form.email), typed or saved.token)


def _require(checked: Checked) -> None:
    """Signing in needs the URL and token."""
    if not checked.base_url:
        raise HTTPException(422, "Enter the Jira site URL.")
    if not checked.token:
        raise HTTPException(422, "Enter an API token.")


def _set(jira: dict, key: str, value) -> None:
    """Write one setting, replacing the snake_case spelling config.json also accepts."""
    snake = re.sub(r"[A-Z]", lambda match: "_" + match[0].lower(), key)
    if snake != key:
        jira.pop(snake, None)
    jira[key] = value


@router.put("")
async def save_jira_settings(payload: JiraSettings, state: AppState = Depends(get_state)):
    """Save the Jira settings; they apply at once. The credential is written first and put back if
    config.json cannot be written, so the two never disagree."""
    async with state.config_lock:
        raw = _read_raw(state)
        saved = _saved_jira(state, raw)
        checked = _check(saved, payload)
        if payload.enabled:
            _require(checked)
        site = site_origin(checked.base_url) if state.secrets.available else None
        credential = Credential(site, checked.token) if site and checked.token else None

        jira = raw.setdefault("jira", {})
        _set(jira, "enabled", payload.enabled)
        _set(jira, "baseUrl", checked.base_url)
        _set(jira, "email", checked.email)
        _set(jira, "autoTransitionStatus", _clean(payload.auto_transition_status))
        _set(jira, "autoTransitionFromStatuses", _clean_list(payload.auto_transition_from_statuses))
        _set(jira, "prCreatedTransitionStatus", _clean(payload.pr_created_transition_status))
        _set(jira, "prCreatedTransitionFromStatuses", _clean_list(payload.pr_created_transition_from_statuses))
        if credential:
            in_file = None
        else:
            # With a store but no site to keep it for, a token already in the file stays, and a
            # stored one must not land there.
            in_file = saved.api_token if state.secrets.available else checked.token
        _set(jira, "apiToken", in_file)
        updated = _validated(raw, 422).jira

        entry = jira_entry(state.config_file)
        try:
            previous = state.secrets.load(entry) if credential else None
            if credential:
                state.secrets.save(entry, credential)
        except SecretError as exc:
            raise HTTPException(500, str(exc)) from exc
        try:
            _save_raw(state, raw)
        except HTTPException:
            if credential:
                with contextlib.suppress(SecretError):
                    state.secrets.save(entry, previous) if previous else state.secrets.delete(entry)
            raise
        updated._stored_token = credential.token if credential else None
        state.config.jira = updated
        return system_info(state)


@router.post("/test")
async def test_jira_connection(payload: Connection, state: AppState = Depends(get_state)):
    """Sign in with the form's values without saving them, and say as whom."""
    saved = _saved_jira(state, _read_raw(state))
    checked = _check(saved, payload)
    _require(checked)
    jira = saved.model_copy(update={"base_url": checked.base_url, "email": checked.email, "api_token": checked.token})
    try:
        return {"account": await JiraService(jira).fetch_myself()}
    except JiraError as exc:
        raise HTTPException(502, str(exc)) from exc
