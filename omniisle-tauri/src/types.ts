export type ViewMode = 'island' | 'settings'
export type RunState = 'ready' | 'queued' | 'running' | 'success' | 'error'
export type LogLevel = 'info' | 'warn' | 'queue' | 'stdout' | 'stderr' | 'success' | 'error'

export const stateMeta: Record<RunState, { text: string; tone: string }> = {
  ready: { text: '准备就绪', tone: 'tone-ready' },
  queued: { text: '排队中', tone: 'tone-queued' },
  running: { text: '处理中...', tone: 'tone-running' },
  success: { text: '执行成功', tone: 'tone-success' },
  error: { text: '执行失败', tone: 'tone-error' },
}

export type LogEntry = {
  id: number
  level: LogLevel
  text: string
  at: string
}

export type ScriptRunResult = {
  success: boolean
  exit_code: number
  stdout: string
  stderr: string
}

export type ScriptLogEvent = {
  stream: 'stdout' | 'stderr'
  line: string
}

export type ScriptMenuItem = {
  label: string
  script: string
}

export type StartupJob = {
  script: string
  target_path?: string | null
}

export type QueueJob = {
  label: string
  script: string
  targetPath?: string
}

export type SystemIntegrationConfig = {
  auto_start_enabled: boolean
  context_menu_enabled: boolean
}

export type EnvConfigItem = {
  id: number
  name: string
  value: string
}

export type EnvConfigPayload = {
  name: string
  executable_path: string
}

export type DataDirectoryInfo = {
  data_root: string
  configs_dir: string
  logs_dir: string
  using_default: boolean
}
