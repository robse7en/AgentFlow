// What the canvas shows of a task. Pure, so node can check it (see `check-canvas.mts`).
import type { TaskSnapshot } from '@/api/types'

const GATE = 'requirements_gate'

/** Whether the task has no requirements step for a person: autopilot passes it, unless it needs one after all. */
export function skipsRequirements(task: Pick<TaskSnapshot, 'autopilot' | 'attention'>): boolean {
  return !!task.autopilot && !task.attention?.some((item) => item.nodeKey === GATE)
}

/** The task as the canvas draws it: without a skipped requirements step, its neighbours joined up. */
export function shownTask<T extends Pick<TaskSnapshot, 'nodes' | 'edges' | 'autopilot' | 'attention'>>(task: T): T {
  if (!skipsRequirements(task)) return task
  const after = task.edges.filter((edge) => edge.source === GATE)
  return {
    ...task,
    nodes: task.nodes.filter((node) => node.key !== GATE),
    edges: task.edges.filter((edge) => edge.source !== GATE)
      .flatMap((edge) => (edge.target === GATE ? after.map(({ target }) => ({ ...edge, target })) : [edge])),
  }
}
