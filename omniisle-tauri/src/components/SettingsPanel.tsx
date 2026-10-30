import { APP_AUTHOR, APP_VERSION, ENV_NAME_OPTIONS, IDLE_HIDE_OPTIONS } from '../appConfig'
import type { EnvConfigItem, ScriptMenuItem } from '../types'

type SettingsPanelProps = {
  autoStartEnabled: boolean
  contextMenuEnabled: boolean
  idleHideSeconds: number
  savingSystemIntegration: boolean
  savingIdleHide: boolean
  dataDirectoryInput: string
  savingDataDirectory: boolean
  pickingDataDirectory: boolean
  openingUserDataFolder: boolean
  actionFeedbackKey: string | null
  envConfigs: EnvConfigItem[]
  savingEnvConfigs: boolean
  pickingEnvRowId: number | null
  scriptItems: ScriptMenuItem[]
  savingScripts: boolean
  refreshingScripts: boolean
  editingScriptName: string | null
  pendingDeleteScript: ScriptMenuItem | null
  showAddScriptForm: boolean
  newScriptName: string
  newScriptLabel: string
  onBack: () => void
  onSaveSystemIntegration: (autoStart: boolean, contextMenu: boolean) => void
  onSaveIdleHideSeconds: (seconds: number) => void
  onOpenUserDataFolder: () => void
  onPickDataDirectory: () => void
  onResetDataDirectory: () => void
  onUpdateEnvRow: (id: number, patch: Partial<EnvConfigItem>) => void
  onResolveEnvRow: (row: EnvConfigItem) => void
  onRemoveEnvRow: (id: number) => void
  onAddEnvRow: () => void
  onRefreshScripts: () => void
  onRunScript: (item: ScriptMenuItem) => void
  onEditScript: (item: ScriptMenuItem) => void
  onRequestDeleteScript: (item: ScriptMenuItem) => void
  onCancelDeleteScript: () => void
  onConfirmDeleteScript: () => void
  onStartAddScript: () => void
  onCancelAddScript: () => void
  onAddScript: () => void
  onNewScriptNameChange: (value: string) => void
  onNewScriptLabelChange: (value: string) => void
  onOpenGithub: () => void
}

/** Options for one environment row, preserving legacy names such as RUST that
 * are no longer offered for new rows but still exist in saved configs. */
const envOptionsFor = (name: string): readonly string[] =>
  ENV_NAME_OPTIONS.includes(name as (typeof ENV_NAME_OPTIONS)[number])
    ? ENV_NAME_OPTIONS
    : [name, ...ENV_NAME_OPTIONS]

export default function SettingsPanel({
  autoStartEnabled,
  contextMenuEnabled,
  idleHideSeconds,
  savingSystemIntegration,
  savingIdleHide,
  dataDirectoryInput,
  savingDataDirectory,
  pickingDataDirectory,
  openingUserDataFolder,
  actionFeedbackKey,
  envConfigs,
  savingEnvConfigs,
  pickingEnvRowId,
  scriptItems,
  savingScripts,
  refreshingScripts,
  editingScriptName,
  pendingDeleteScript,
  showAddScriptForm,
  newScriptName,
  newScriptLabel,
  onBack,
  onSaveSystemIntegration,
  onSaveIdleHideSeconds,
  onOpenUserDataFolder,
  onPickDataDirectory,
  onResetDataDirectory,
  onUpdateEnvRow,
  onResolveEnvRow,
  onRemoveEnvRow,
  onAddEnvRow,
  onRefreshScripts,
  onRunScript,
  onEditScript,
  onRequestDeleteScript,
  onCancelDeleteScript,
  onConfirmDeleteScript,
  onStartAddScript,
  onCancelAddScript,
  onAddScript,
  onNewScriptNameChange,
  onNewScriptLabelChange,
  onOpenGithub,
}: SettingsPanelProps) {
  return (
    <>
      <header className="settings-top panel-settings-top">
        <button
          type="button"
          className="back-btn"
          onClick={onBack}
          aria-label="返回"
          title="返回主界面"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path
              fill="currentColor"
              d="M14.71 6.29a1 1 0 0 1 0 1.42L10.41 12l4.3 4.29a1 1 0 1 1-1.42 1.42l-5-5a1 1 0 0 1 0-1.42l5-5a1 1 0 0 1 1.42 0Z"
            />
          </svg>
        </button>
        <h1>OmniIsle 设置</h1>
      </header>

      <section className="settings-card panel-settings-card">
        <h2>系统集成</h2>
        <div className="setting-toggle-grid">
          <div className="setting-toggle-item">
            <span className="setting-tip">开机自启动</span>
            <button
              type="button"
              className="switch-btn"
              aria-label="切换开机自启动"
              aria-pressed={autoStartEnabled}
              title={autoStartEnabled ? '关闭开机自启动' : '开启开机自启动'}
              disabled={savingSystemIntegration}
              onClick={() => onSaveSystemIntegration(!autoStartEnabled, contextMenuEnabled)}
            >
              <span className="switch-thumb" />
            </button>
          </div>
          <div className="setting-toggle-item">
            <span className="setting-tip">加入右键菜单栏</span>
            <button
              type="button"
              className="switch-btn"
              aria-label="切换右键菜单栏"
              aria-pressed={contextMenuEnabled}
              title={contextMenuEnabled ? '关闭右键菜单栏' : '开启右键菜单栏'}
              disabled={savingSystemIntegration}
              onClick={() => onSaveSystemIntegration(autoStartEnabled, !contextMenuEnabled)}
            >
              <span className="switch-thumb" />
            </button>
          </div>
        </div>
        <div className="idle-hide-row">
          <span className="setting-tip">最小岛无交互自动隐藏</span>
          <select
            className="idle-hide-select"
            value={idleHideSeconds}
            disabled={savingIdleHide}
            onChange={(event) => {
              onSaveIdleHideSeconds(Number(event.target.value))
            }}
          >
            {IDLE_HIDE_OPTIONS.map((option) => (
              <option key={`idle-${option.value}`} value={option.value}>{option.label}</option>
            ))}
          </select>
        </div>
      </section>

      <section className="settings-card panel-settings-card">
        <div className="data-dir-head">
          <div className="data-dir-title-wrap">
            <h2>用户数据目录</h2>
            <p>用于存放 scripts、logs 与配置。默认路径在 AppData，可手动改到其他盘符。</p>
          </div>
          <div className="data-dir-head-actions">
            <button
              type="button"
              className={`script-icon-btn ${actionFeedbackKey === 'open-user-data' ? 'is-pressed' : ''}`}
              aria-label="打开用户数据目录"
              title="打开用户数据目录"
              disabled={openingUserDataFolder || savingDataDirectory || pickingDataDirectory}
              onClick={onOpenUserDataFolder}
            >
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path
                  fill="currentColor"
                  d="M14 2H7a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7l-5-5Zm0 2.5L16.5 7H14V4.5ZM9 11h6a1 1 0 1 1 0 2H9a1 1 0 1 1 0-2Zm0 4h6a1 1 0 1 1 0 2H9a1 1 0 1 1 0-2Z"
                />
              </svg>
            </button>
          </div>
        </div>
        <div className="data-dir-row">
          <input
            className="data-dir-input"
            type="text"
            value={dataDirectoryInput}
            placeholder="例如 D:/OmniIsleData"
            readOnly
            disabled={savingDataDirectory || pickingDataDirectory}
          />
          <button
            type="button"
            className="env-action-btn"
            aria-label="选择数据目录"
            title="选择目录"
            disabled={savingDataDirectory || pickingDataDirectory}
            onClick={onPickDataDirectory}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path
                fill="currentColor"
                d="M10 4a2 2 0 0 1 1.4.6l1 1H19a2 2 0 0 1 2 2v8.5A2.5 2.5 0 0 1 18.5 18h-13A2.5 2.5 0 0 1 3 15.5v-9A2.5 2.5 0 0 1 5.5 4H10Zm0 2H5.5a.5.5 0 0 0-.5.5v9c0 .28.22.5.5.5h13a.5.5 0 0 0 .5-.5V8a.5.5 0 0 0-.5-.5h-6.93a2 2 0 0 1-1.4-.58L10 6Z"
              />
            </svg>
          </button>
          <button
            type="button"
            className="env-action-btn env-action-btn-danger"
            aria-label="恢复默认数据目录"
            title="恢复默认目录"
            disabled={savingDataDirectory || pickingDataDirectory}
            onClick={onResetDataDirectory}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path
                fill="currentColor"
                d="M12 4a8 8 0 1 1-7.75 10h2.07A6 6 0 1 0 8 8.52V11H2V5h2v1.72A7.96 7.96 0 0 1 12 4Z"
              />
            </svg>
          </button>
        </div>
      </section>

      <section className="settings-card panel-settings-card">
        <h2>运行环境</h2>
        <p>每行一个运行环境，可新增更多环境并在系统中检索默认命令。</p>
        <div className="env-config-list">
          {envConfigs.map((row) => (
            <div key={`env-${row.id}`} className="env-config-row">
              <select
                className="env-name-select"
                value={row.name}
                disabled={savingEnvConfigs || pickingEnvRowId === row.id}
                onChange={(event) => {
                  onUpdateEnvRow(row.id, { name: event.target.value })
                }}
              >
                {envOptionsFor(row.name).map((option) => (
                  <option key={option} value={option}>{option}</option>
                ))}
              </select>
              <input
                className="env-value-input"
                type="text"
                value={row.value}
                placeholder="请使用右侧搜索图标选择运行环境路径"
                readOnly
                disabled={savingEnvConfigs || pickingEnvRowId === row.id}
              />
              <button
                type="button"
                className="env-action-btn"
                aria-label="系统检索"
                title="系统检索"
                disabled={savingEnvConfigs || pickingEnvRowId === row.id}
                onClick={() => onResolveEnvRow(row)}
              >
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <path
                    fill="currentColor"
                    d="M10.5 3a7.5 7.5 0 1 0 4.86 13.22l4.2 4.2a1 1 0 0 0 1.42-1.42l-4.2-4.2A7.5 7.5 0 0 0 10.5 3Zm0 2a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11Z"
                  />
                </svg>
              </button>
              <button
                type="button"
                className="env-action-btn env-action-btn-danger"
                aria-label="删除环境配置"
                title="删除"
                onClick={() => onRemoveEnvRow(row.id)}
                disabled={envConfigs.length <= 1 || savingEnvConfigs || pickingEnvRowId === row.id}
              >
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <path
                    fill="currentColor"
                    d="M9 3a1 1 0 0 0-1 1v1H5a1 1 0 1 0 0 2h1l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12h1a1 1 0 1 0 0-2h-3V4a1 1 0 0 0-1-1H9Zm2 2h2v1h-2V5Zm-2 4a1 1 0 0 1 1 1v7a1 1 0 1 1-2 0v-7a1 1 0 0 1 1-1Zm6 0a1 1 0 0 1 1 1v7a1 1 0 1 1-2 0v-7a1 1 0 0 1 1-1Z"
                  />
                </svg>
              </button>
            </div>
          ))}
        </div>
        <button
          type="button"
          className="ghost-btn"
          onClick={onAddEnvRow}
          aria-label="添加运行环境"
          title="添加运行环境"
          disabled={savingEnvConfigs || pickingEnvRowId !== null}
        >
          + 添加运行环境
        </button>
      </section>

      <section className="settings-card panel-settings-card">
        <div className="script-manage-head">
          <h2>脚本管理</h2>
          <button
            type="button"
            className={`script-icon-btn ${refreshingScripts ? 'is-working' : ''}`}
            aria-label="刷新脚本列表"
            title="刷新脚本列表并同步右键菜单"
            onClick={onRefreshScripts}
            disabled={savingScripts || refreshingScripts}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path
                fill="currentColor"
                d="M12 5a7 7 0 0 1 6.32 4H16a1 1 0 1 0 0 2h4.5A1.5 1.5 0 0 0 22 9.5V5a1 1 0 1 0-2 0v1.44A9 9 0 1 0 21 12a1 1 0 1 0-2 0 7 7 0 1 1-7-7Z"
              />
            </svg>
          </button>
        </div>
        <p>支持新增、编辑、删除；运行时根据脚本类型自动匹配运行环境。</p>
        <ul className="script-list">
          {scriptItems.length === 0 && (
            <li>
              <div className="script-label">
                <span className="script-name">暂无脚本</span>
                <span className="script-file">请点击下方“添加脚本”</span>
              </div>
            </li>
          )}
          {scriptItems.map((item) => (
            <li key={`manage-${item.script}`}>
              <div className="script-label" title={`${item.label}\n${item.script}`}>
                <span className="script-name">{item.label}</span>
                <span className="script-file">{item.script}</span>
              </div>
              <div className="script-actions">
                <button
                  type="button"
                  className={`script-icon-btn ${actionFeedbackKey === `run-${item.script}` ? 'is-pressed' : ''}`}
                  onClick={() => onRunScript(item)}
                  aria-label="运行脚本"
                  title="运行"
                  disabled={savingScripts}
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path fill="currentColor" d="M8 5v14l11-7-11-7Z" />
                  </svg>
                </button>
                <button
                  type="button"
                  className={`script-icon-btn ${actionFeedbackKey === `edit-${item.script}` ? 'is-pressed' : ''} ${editingScriptName === item.script ? 'is-working' : ''}`}
                  onClick={() => onEditScript(item)}
                  aria-label="编辑脚本"
                  title="编辑"
                  disabled={savingScripts || editingScriptName === item.script}
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path
                      fill="currentColor"
                      d="M3 17.25V21h3.75L17.8 9.94l-3.75-3.75L3 17.25Zm17.71-10.04a1.003 1.003 0 0 0 0-1.42l-2.5-2.5a1.003 1.003 0 0 0-1.42 0l-1.96 1.96 3.75 3.75 2.13-1.79Z"
                    />
                  </svg>
                </button>
                <button type="button" className="script-icon-btn script-icon-btn-danger" onClick={() => onRequestDeleteScript(item)} aria-label="删除脚本" title="删除" disabled={savingScripts}>
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path
                      fill="currentColor"
                      d="M9 3a1 1 0 0 0-1 1v1H5a1 1 0 1 0 0 2h1l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12h1a1 1 0 1 0 0-2h-3V4a1 1 0 0 0-1-1H9Zm2 2h2v1h-2V5Zm-2 4a1 1 0 0 1 1 1v7a1 1 0 1 1-2 0v-7a1 1 0 0 1 1-1Zm6 0a1 1 0 0 1 1 1v7a1 1 0 1 1-2 0v-7a1 1 0 0 1 1-1Z"
                    />
                  </svg>
                </button>
              </div>
            </li>
          ))}
        </ul>
        {pendingDeleteScript && (
          <div className="script-delete-confirm" role="alertdialog" aria-live="assertive" aria-label="确认删除脚本">
            <p>
              确认删除脚本 <strong>{pendingDeleteScript.script}</strong> 吗？
            </p>
            <span>将同时删除配置项与脚本文件。</span>
            <div className="script-create-actions">
              <button type="button" className="script-create-btn" onClick={onCancelDeleteScript} disabled={savingScripts} aria-label="取消删除脚本" title="取消删除脚本">
                取消
              </button>
              <button type="button" className="script-create-btn script-delete-confirm-btn" onClick={onConfirmDeleteScript} disabled={savingScripts} aria-label="确认删除脚本" title="确认删除脚本">
                {savingScripts ? '删除中...' : '确认删除'}
              </button>
            </div>
          </div>
        )}
        {showAddScriptForm && (
          <div className="script-create-panel">
            <label className="script-create-field">
              <span>脚本文件名</span>
              <input
                className="script-create-input"
                type="text"
                value={newScriptName}
                placeholder="如 task.py / task.cpp / task.js / task.java"
                disabled={savingScripts}
                onChange={(event) => onNewScriptNameChange(event.target.value)}
              />
            </label>
            <label className="script-create-field">
              <span>显示名称</span>
              <input
                className="script-create-input"
                type="text"
                value={newScriptLabel}
                placeholder="可留空，默认使用文件名"
                disabled={savingScripts}
                onChange={(event) => onNewScriptLabelChange(event.target.value)}
              />
            </label>
            <div className="script-create-actions">
              <button type="button" className="script-create-btn" onClick={onCancelAddScript} disabled={savingScripts} aria-label="取消新增脚本" title="取消新增脚本">
                取消
              </button>
              <button type="button" className="script-create-btn script-create-btn-primary" onClick={onAddScript} disabled={savingScripts} aria-label="创建并编辑脚本" title="创建并编辑脚本">
                {savingScripts ? '创建中...' : '创建并编辑'}
              </button>
            </div>
          </div>
        )}
        <button
          type="button"
          className="ghost-btn"
          onClick={showAddScriptForm ? onCancelAddScript : onStartAddScript}
          aria-label={showAddScriptForm ? '取消新增脚本' : '添加脚本'}
          title={showAddScriptForm ? '取消新增脚本' : '添加脚本'}
          disabled={savingScripts}
        >
          {showAddScriptForm ? '取消新增' : '+ 添加脚本'}
        </button>
      </section>

      <section className="settings-card panel-settings-card">
        <h2>版本信息</h2>
        <div className="about-lines">
          <p>
            <span>产品</span>
            <strong>OmniIsle</strong>
            <span className="sep">|</span>
            <span>版本</span>
            <strong>{APP_VERSION}</strong>
          </p>
          <p>
            <span>作者</span>
            <strong>{APP_AUTHOR}</strong>
            <button
              type="button"
              className="github-link compact"
              aria-label="打开 Github 仓库"
              title="打开 Github 仓库"
              onClick={onOpenGithub}
            >
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path
                  fill="currentColor"
                  d="M12 2C6.48 2 2 6.58 2 12.22c0 4.5 2.87 8.32 6.84 9.66.5.1.68-.22.68-.49 0-.24-.01-1.03-.01-1.86-2.78.62-3.37-1.21-3.37-1.21-.45-1.2-1.11-1.52-1.11-1.52-.91-.64.07-.63.07-.63 1 .08 1.53 1.05 1.53 1.05.9 1.57 2.36 1.12 2.93.86.09-.67.35-1.12.63-1.38-2.22-.26-4.56-1.14-4.56-5.06 0-1.12.39-2.04 1.03-2.75-.1-.26-.45-1.31.1-2.72 0 0 .84-.27 2.75 1.05A9.28 9.28 0 0 1 12 6.77a9.3 9.3 0 0 1 2.5.35c1.9-1.32 2.74-1.05 2.74-1.05.55 1.41.2 2.46.1 2.72.64.71 1.03 1.63 1.03 2.75 0 3.93-2.34 4.8-4.57 5.05.36.31.67.92.67 1.86 0 1.34-.01 2.42-.01 2.74 0 .27.18.59.69.49A10.25 10.25 0 0 0 22 12.22C22 6.58 17.52 2 12 2Z"
                />
              </svg>
            </button>
          </p>
        </div>
      </section>
    </>
  )
}
