import { invoke } from '@tauri-apps/api/core'
import type {
  DataDirectoryInfo,
  EnvConfigPayload,
  ScriptMenuItem,
  ScriptRunResult,
  StartupJob,
  SystemIntegrationConfig,
} from '../types'

/**
 * Typed wrappers around the Tauri commands. Keeping the command names and
 * argument casing in one place avoids the snake_case/camelCase mismatches that
 * are easy to introduce when invoking directly from components.
 */
export const api = {
  runScript: (scriptName: string, targetPath?: string) =>
    invoke<ScriptRunResult>('run_script', { scriptName, targetPath }),

  getScriptCatalog: () => invoke<ScriptMenuItem[]>('get_script_catalog'),
  createScriptItem: (label: string, scriptName: string) =>
    invoke<ScriptMenuItem[]>('create_script_item', { label, scriptName }),
  openScriptInEditor: (scriptName: string) =>
    invoke<void>('open_script_in_editor', { scriptName }),
  deleteScriptItem: (scriptName: string) =>
    invoke<ScriptMenuItem[]>('delete_script_item', { scriptName }),

  getSystemIntegration: () =>
    invoke<SystemIntegrationConfig>('get_system_integration_config'),
  setSystemIntegration: (autoStartEnabled: boolean, contextMenuEnabled: boolean) =>
    invoke<SystemIntegrationConfig>('set_system_integration_config', {
      autoStartEnabled,
      contextMenuEnabled,
    }),

  getEnvironmentConfigs: () => invoke<EnvConfigPayload[]>('get_environment_configs'),
  setEnvironmentConfigs: (environments: EnvConfigPayload[]) =>
    invoke<EnvConfigPayload[]>('set_environment_configs', { environments }),

  getIdleHideSeconds: () => invoke<number>('get_idle_hide_seconds'),
  setIdleHideSeconds: (idleHideSeconds: number) =>
    invoke<number>('set_idle_hide_seconds', { idleHideSeconds }),

  getDataDirectoryInfo: () =>
    invoke<DataDirectoryInfo>('get_data_directory_info'),
  setDataDirectoryRoot: (dataRoot: string) =>
    invoke<DataDirectoryInfo>('set_data_directory_root', { dataRoot }),

  pickDataDirectory: () => invoke<string | null>('pick_data_directory'),
  pickEnvironmentExecutable: () =>
    invoke<string | null>('pick_environment_executable'),

  openUrl: (url: string) => invoke<void>('open_url', { url }),
  openUserDataFolder: () => invoke<string>('open_user_data_folder'),
  openLogsFolder: () => invoke<string>('open_logs_folder'),

  writeAppLog: (level: 'ERROR' | 'WARN' | 'INFO', message: string) =>
    invoke<void>('write_app_log', { level, message }),

  takeStartupJob: () => invoke<StartupJob | null>('take_startup_job'),
  syncMainWindowSize: (mode: 'collapsed' | 'expanded' | 'settings') =>
    invoke<void>('sync_main_window_size', { mode }),
}

/** Writes a message to the on-disk application log (fire-and-forget). */
export const logToFile = (level: 'ERROR' | 'WARN' | 'INFO', message: string) => {
  void api.writeAppLog(level, message).catch(() => {})
}
