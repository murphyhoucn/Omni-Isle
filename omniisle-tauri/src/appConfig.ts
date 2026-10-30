export const EXPANDED_WIDTH = 650
export const COLLAPSED_WIDTH = 300
export const APP_VERSION = '0.1.1'
export const APP_AUTHOR = 'Murphy Hou'
export const GITHUB_REPO_URL = 'https://github.com/murphyhoucn/omni-isle'
export const DEBUG_BODY_BOUNDS = false // 调试用，是否显示主窗口边界框

export const POST_RUN_HIDE_SECONDS = 5 // 任务完成后自动隐藏的短暂延迟（秒）

export const IDLE_HIDE_OPTIONS = [
  { value: 5, label: '5 秒' },
  { value: 10, label: '10 秒' },
  { value: 30, label: '30 秒' },
  { value: 60, label: '60 秒' },
  { value: 120, label: '120 秒' },
  { value: 0, label: '永不自动隐藏' },
] as const

// RUST is intentionally absent: the backend has no Rust script runtime, so
// offering it would create a configuration that can never run.
export const ENV_NAME_OPTIONS = ['PYTHON', 'NODE', 'GCC/G++', 'JAVA', 'CUSTOM'] as const
