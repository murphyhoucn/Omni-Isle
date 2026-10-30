import { AnimatePresence, motion } from 'framer-motion'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import './App.css'
import {
  COLLAPSED_WIDTH,
  DEBUG_BODY_BOUNDS,
  EXPANDED_WIDTH,
  GITHUB_REPO_URL,
  POST_RUN_HIDE_SECONDS,
} from './appConfig'
import RuntimePanel from './components/RuntimePanel'
import SettingsPanel from './components/SettingsPanel'
import { api, logToFile } from './lib/api'
import { stateMeta } from './types'
import type {
  DataDirectoryInfo,
  EnvConfigItem,
  EnvConfigPayload,
  LogEntry,
  LogLevel,
  QueueJob,
  RunState,
  ScriptLogEvent,
  ScriptMenuItem,
  StartupJob,
  ViewMode,
} from './types'

const nowStamp = () =>
  new Date().toLocaleTimeString('zh-CN', {
    hour12: false,
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  })

const toEnvPayload = (rows: EnvConfigItem[]): EnvConfigPayload[] =>
  rows.map((row) => ({
    name: row.name,
    executable_path: row.value,
  }))

const mapEnvPayloads = (items: EnvConfigPayload[]): EnvConfigItem[] =>
  items.map((item, index) => ({
    id: index + 1,
    name: item.name,
    value: item.executable_path,
  }))

/**
 * 主应用组件，包含整个应用的逻辑和UI渲染
 */
function App() {
  // 视图模式状态管理
  const [viewMode, setViewMode] = useState<ViewMode>('island') // 当前视图模式
  const [wide, setWide] = useState(false) // 是否展开状态
  const [showPanel, setShowPanel] = useState(false)
  const [runState, setRunState] = useState<RunState>('ready')
  const [windowVisible, setWindowVisible] = useState(true)
  const [logs, setLogs] = useState<LogEntry[]>([ // 日志列表
    { id: 1, level: 'info', text: 'OmniIsle online', at: nowStamp() },
  ])
  const [scriptItems, setScriptItems] = useState<ScriptMenuItem[]>([]) // 脚本项目列表
  const [busy, setBusy] = useState(false) // 是否忙碌状态
  const [savingScripts, setSavingScripts] = useState(false) // 是否正在保存脚本
  const [refreshingScripts, setRefreshingScripts] = useState(false) // 是否正在刷新脚本列表
  const [queue, setQueue] = useState<QueueJob[]>([]) // 任务队列
  const [activeJob, setActiveJob] = useState<QueueJob | null>(null) // 当前活动任务
  const [autoStartEnabled, setAutoStartEnabled] = useState(false) // 是否启用自启动
  const [contextMenuEnabled, setContextMenuEnabled] = useState(false) // 是否启用右键菜单
  const [savingSystemIntegration, setSavingSystemIntegration] = useState(false) // 是否正在保存系统集成设置
  const [savingEnvConfigs, setSavingEnvConfigs] = useState(false) // 是否正在保存环境配置
  const [savingIdleHide, setSavingIdleHide] = useState(false) // 是否正在保存自动隐藏设置
  const [savingDataDirectory, setSavingDataDirectory] = useState(false) // 是否正在保存数据目录
  const [openingUserDataFolder, setOpeningUserDataFolder] = useState(false) // 是否正在打开用户数据目录
  const [pickingDataDirectory, setPickingDataDirectory] = useState(false) // 是否正在选择数据目录
  const [idleHideSeconds, setIdleHideSeconds] = useState(60) // 自动隐藏秒数，0=永不隐藏
  const [dataDirectoryInput, setDataDirectoryInput] = useState('') // 数据目录输入值
  const [pickingEnvRowId, setPickingEnvRowId] = useState<number | null>(null) // 正在选择的环境配置ID
  const [editingScriptName, setEditingScriptName] = useState<string | null>(null) // 正在编辑的脚本名称
  const [actionFeedbackKey, setActionFeedbackKey] = useState<string | null>(null) // 操作反馈键
  const [showAddScriptForm, setShowAddScriptForm] = useState(false) // 是否显示添加脚本表单
  const [pendingDeleteScript, setPendingDeleteScript] = useState<ScriptMenuItem | null>(null) // 待确认删除的脚本
  const [newScriptName, setNewScriptName] = useState('') // 新脚本名称
  const [newScriptLabel, setNewScriptLabel] = useState('') // 新脚本标签
  const [envConfigs, setEnvConfigs] = useState<EnvConfigItem[]>([ // 环境配置列表
    { id: 1, name: 'PYTHON', value: 'python' },
    { id: 2, name: 'NODE', value: 'node' },
  ])

  // DOM引用
  const panelRef = useRef<HTMLDivElement | null>(null) // 面板引用
  const logRef = useRef<HTMLDivElement | null>(null) // 日志区域引用
  const logIdRef = useRef(2) // 日志ID计数器
  const scriptItemsRef = useRef<ScriptMenuItem[]>([])
  const envRowIdRef = useRef(3) // 环境配置行ID计数器
  const openTimer = useRef<number | null>(null) // 打开定时器
  const closeTimer = useRef<number | null>(null) // 关闭定时器
  const actionFeedbackTimer = useRef<number | null>(null) // 操作反馈定时器
  const lastInteractionMsRef = useRef(Date.now()) // 最近一次交互时间戳
  const idleHideInProgressRef = useRef(false) // 防止并发触发隐藏
  const justFinishedRunRef = useRef(false) // 标记刚刚完成了一次任务运行
  const nativeDialogOpenRef = useRef(false) // 原生文件对话框打开时抑制失焦自动收起
  const queuePumpLockRef = useRef(false) // 防止 StrictMode 重复触发队列消费

  // 计算属性
  const meta = useMemo(() => stateMeta[runState], [runState]) // 根据运行状态获取元数据
  const statusText = useMemo(() => { // 状态文本
    if (runState === 'running' && queue.length > 0) {
      return `处理中... 队列 ${queue.length}`
    }
    if (runState === 'queued') {
      return queue.length > 0 ? `排队中 ${queue.length}` : '排队中'
    }
    return meta.text
  }, [meta.text, queue.length, runState])

  // 清除所有定时器
  const clearTimers = useCallback(() => {
    if (openTimer.current) {
      window.clearTimeout(openTimer.current)
      openTimer.current = null
    }
    if (closeTimer.current) {
      window.clearTimeout(closeTimer.current)
      closeTimer.current = null
    }
    if (actionFeedbackTimer.current) {
      window.clearTimeout(actionFeedbackTimer.current)
      actionFeedbackTimer.current = null
    }
  }, [])

  const markInteraction = useCallback(() => {
    lastInteractionMsRef.current = Date.now()
    justFinishedRunRef.current = false
  }, [])

  const pushLog = useCallback((level: LogLevel, text: string) => {
    const id = logIdRef.current
    logIdRef.current += 1

    setLogs((prev) => [...prev, { id, level, text, at: nowStamp() }].slice(-180))
  }, [])

  // 打开面板
  const openIsland = useCallback(() => {
    clearTimers()
    setWindowVisible(true)
    lastInteractionMsRef.current = Date.now()
    setWide(true)
    openTimer.current = window.setTimeout(() => {
      setShowPanel(true)
      openTimer.current = null
    }, 85)
  }, [clearTimers])

  // 关闭面板
  const closeIsland = useCallback(() => {
    clearTimers()
    setShowPanel(false)
    setViewMode('island')
    closeTimer.current = window.setTimeout(() => {
      setWide(false)
      closeTimer.current = null
    }, 95)
  }, [clearTimers])

  const hideWindowByIdle = useCallback(async () => {
    if (idleHideInProgressRef.current || !windowVisible) {
      return
    }
    idleHideInProgressRef.current = true
    logToFile('INFO', `idle auto-hide triggered: ${idleHideSeconds}s`)
    closeIsland()
    try {
      // Give the collapse animation a brief moment before hiding the native window.
      await new Promise((resolve) => {
        window.setTimeout(resolve, 120)
      })
      await getCurrentWindow().hide()
      setWindowVisible(false)
      pushLog('info', '长时间无交互，已自动隐藏界面（托盘常驻）')
    } catch (error) {
      logToFile('ERROR', `idle auto-hide hide() failed: ${String(error)}`)
    } finally {
      idleHideInProgressRef.current = false
    }
  }, [closeIsland, idleHideSeconds, pushLog, windowVisible])

  // 原生文件对话框打开期间窗口必然失焦，此时不应把面板当作“用户点击了外部”收起。
  const withNativeDialog = useCallback(async <T,>(task: () => Promise<T>): Promise<T> => {
    nativeDialogOpenRef.current = true
    try {
      return await task()
    } finally {
      window.setTimeout(() => {
        nativeDialogOpenRef.current = false
      }, 300)
    }
  }, [])

  const enqueueStartupJob = useCallback((startup: StartupJob, source: string) => {
    if (!startup.script) {
      return
    }

    const matched = scriptItemsRef.current.find((item) => item.script === startup.script)
    const targetPath = startup.target_path ?? undefined
    const nextJob: QueueJob = {
      label: matched?.label ?? startup.script,
      script: startup.script,
      targetPath,
    }

    setViewMode('island')
    openIsland()
    setQueue((prev) => [...prev, nextJob])
    setRunState((prev) => (prev === 'running' ? prev : 'queued'))
    pushLog('queue', `${source}: ${nextJob.label}${targetPath ? ` (${targetPath})` : ''}`)
    logToFile('INFO', `startup job enqueued: ${nextJob.script}${targetPath ? ` target=${targetPath}` : ''}`)
  }, [openIsland, pushLog])

  // 后端可能一次排入多个任务（例如快速连续右键触发），因此循环取空队列。
  const consumePendingStartupJob = useCallback(async (source: string) => {
    let consumedAny = false

    for (;;) {
      try {
        const startup = await api.takeStartupJob()
        if (!startup?.script) {
          if (!consumedAny) {
            logToFile('INFO', `startup job not available for source: ${source}`)
          }
          return consumedAny
        }

        enqueueStartupJob(startup, source)
        consumedAny = true
      } catch {
        logToFile('WARN', `startup job consume failed for source: ${source}`)
        return consumedAny
      }
    }
  }, [enqueueStartupJob])

  useEffect(() => {
    scriptItemsRef.current = scriptItems
  }, [scriptItems])

  const queueStartupJob = useCallback(async (catalog: ScriptMenuItem[]) => {
    try {
      scriptItemsRef.current = catalog
      await consumePendingStartupJob('右键触发入队')
    } catch {
      pushLog('warn', '未能读取启动参数任务，继续待机')
    }
  }, [consumePendingStartupJob, pushLog])

  const reloadScriptCatalog = useCallback(async (withStartupQueue = false) => {
    let catalog: ScriptMenuItem[] = []

    try {
      const items = await api.getScriptCatalog()
      if (Array.isArray(items)) {
        setScriptItems(items)
        catalog = items
      }
    } catch (error) {
      const errMsg = `读取脚本配置失败: ${String(error)}`
      pushLog('warn', errMsg)
      logToFile('WARN', errMsg)
    }

    if (withStartupQueue) {
      await queueStartupJob(catalog)
    }
  }, [pushLog, queueStartupJob])

  const refreshScriptCatalog = useCallback(async () => {
    setRefreshingScripts(true)
    try {
      await reloadScriptCatalog(false)
      pushLog('success', '脚本列表已刷新，右键菜单已同步更新')
    } finally {
      setRefreshingScripts(false)
    }
  }, [pushLog, reloadScriptCatalog])

  useEffect(() => {
    void reloadScriptCatalog(true)
  }, [reloadScriptCatalog])

  const resolveEnvExecutable = useCallback((envNames: string | string[], fallback: string) => {
    const candidates = Array.isArray(envNames) ? envNames : [envNames]
    const found = envConfigs.find((item) =>
      candidates.some((name) => item.name.trim().toUpperCase() === name.toUpperCase()),
    )
    const configured = found?.value.trim() ?? ''
    return configured || fallback
  }, [envConfigs])

  const runtimeHintForScript = useCallback((scriptName: string) => {
    const ext = scriptName.split('.').pop()?.toLowerCase() ?? ''

    if (ext === 'py') {
      return {
        runtime: 'Python',
        executable: resolveEnvExecutable('PYTHON', 'python'),
        action: `执行脚本: scripts/${scriptName}`,
      }
    }

    if (ext === 'js' || ext === 'mjs' || ext === 'cjs') {
      return {
        runtime: 'Node.js',
        executable: resolveEnvExecutable('NODE', 'node'),
        action: `执行脚本: scripts/${scriptName}`,
      }
    }

    if (ext === 'java') {
      return {
        runtime: 'Java (javac -> java)',
        executable: resolveEnvExecutable('JAVA', 'java'),
        action: `编译并运行: scripts/${scriptName}`,
      }
    }

    if (ext === 'c' || ext === 'cpp' || ext === 'cc' || ext === 'cxx') {
      return {
        runtime: 'GCC/G++',
        executable: resolveEnvExecutable(['GCC/G++', 'GCC'], 'gcc'),
        action: `编译并运行: scripts/${scriptName}`,
      }
    }

    return {
      runtime: '未知',
      executable: '-',
      action: `尝试执行: scripts/${scriptName}`,
    }
  }, [resolveEnvExecutable])

  const executeJob = useCallback(async (job: QueueJob) => {
    setBusy(true)
    setRunState('running')
    const runtimeHint = runtimeHintForScript(job.script)
    pushLog('info', `运行环境: ${runtimeHint.runtime} (${runtimeHint.executable})`)
    pushLog('info', runtimeHint.action)
    if (job.targetPath) {
      pushLog('info', `目标路径: ${job.targetPath}`)
    }

    let gotStreamLog = false
    let unlisten: null | (() => void) = null

    try {
      try {
        unlisten = await listen<ScriptLogEvent>('script-log', (event) => {
          gotStreamLog = true
          if (event.payload.stream === 'stderr') {
            pushLog('stderr', event.payload.line)
          } else {
            pushLog('stdout', event.payload.line)
          }
        })
      } catch {
        pushLog('warn', '实时日志监听不可用，将在任务结束后显示输出')
      }

      const result = await api.runScript(job.script, job.targetPath)

      if (!gotStreamLog) {
        const stdoutLines = result.stdout
          .split(/\r?\n/)
          .map((line) => line.trim())
          .filter(Boolean)
        const stderrLines = result.stderr
          .split(/\r?\n/)
          .map((line) => line.trim())
          .filter(Boolean)

        stdoutLines.forEach((line) => pushLog('stdout', line))
        stderrLines.forEach((line) => pushLog('stderr', line))
      }

      if (result.success) {
        setRunState('success')
        pushLog('success', `任务完成，退出码 ${result.exit_code}`)
      } else {
        setRunState('error')
        pushLog('error', `任务失败，退出码 ${result.exit_code}`)
      }
    } catch (error) {
      setRunState('error')
      const errMsg = `Tauri 后端执行失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      if (unlisten) {
        unlisten()
      }
      lastInteractionMsRef.current = Date.now()
      justFinishedRunRef.current = true
      // Release the pump lock before the state updates that re-arm the effect,
      // otherwise a render could observe the lock while the queue is non-empty.
      queuePumpLockRef.current = false
      setBusy(false)
      setActiveJob(null)
    }
  }, [pushLog, runtimeHintForScript])

  const saveIdleHideSeconds = async (nextSeconds: number) => {
    setSavingIdleHide(true)
    try {
      const saved = await api.setIdleHideSeconds(nextSeconds)
      setIdleHideSeconds(saved)
      lastInteractionMsRef.current = Date.now()
      justFinishedRunRef.current = false
      pushLog('success', `自动隐藏已更新: ${saved === 0 ? '永不自动隐藏' : `${saved} 秒`}`)
    } catch (error) {
      const errMsg = `保存自动隐藏设置失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setSavingIdleHide(false)
    }
  }

  // 显示操作反馈
  const flashActionFeedback = (key: string) => {
    setActionFeedbackKey(key)
    if (actionFeedbackTimer.current) {
      window.clearTimeout(actionFeedbackTimer.current)
    }
    actionFeedbackTimer.current = window.setTimeout(() => {
      setActionFeedbackKey(null)
      actionFeedbackTimer.current = null
    }, 180)
  }

  const queueScriptRun = (item: ScriptMenuItem) => {
    flashActionFeedback(`run-${item.script}`)

    const nextJob: QueueJob = {
      label: item.label,
      script: item.script,
    }

    setQueue((prev) => [...prev, nextJob])
    setRunState((prev) => (prev === 'running' ? prev : 'queued'))
    pushLog('queue', `设置页测试运行入队: ${item.label} (${item.script})`)
    setViewMode('island')
    openIsland()
  }

  const onEditScript = async (item: ScriptMenuItem) => {
    flashActionFeedback(`edit-${item.script}`)
    setEditingScriptName(item.script)
    try {
      await api.openScriptInEditor(item.script)
      pushLog('info', `已用默认编辑器打开: ${item.script}`)
    } catch (error) {
      const errMsg = `打开脚本失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setEditingScriptName((prev) => (prev === item.script ? null : prev))
    }
  }

  const requestDeleteScript = (item: ScriptMenuItem) => {
    setPendingDeleteScript(item)
  }

  const cancelDeleteScript = () => {
    if (savingScripts) {
      return
    }
    setPendingDeleteScript(null)
  }

  const confirmDeleteScript = async () => {
    if (!pendingDeleteScript) {
      return
    }

    const item = pendingDeleteScript
    setSavingScripts(true)
    try {
      const updated = await api.deleteScriptItem(item.script)
      setScriptItems(updated)
      pushLog('success', `已删除脚本: ${item.label} (${item.script})`)
      setPendingDeleteScript(null)
    } catch (error) {
      const errMsg = `删除脚本失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setSavingScripts(false)
    }
  }

  const startAddScript = () => {
    setShowAddScriptForm(true)
    setNewScriptName('')
    setNewScriptLabel('')
  }

  const cancelAddScript = () => {
    setShowAddScriptForm(false)
    setNewScriptName('')
    setNewScriptLabel('')
  }

  const onAddScript = async () => {
    const scriptName = newScriptName.trim()
    if (!scriptName) {
      pushLog('warn', '脚本文件名不能为空')
      return
    }

    const label = newScriptLabel.trim() || scriptName

    setSavingScripts(true)
    try {
      const updated = await api.createScriptItem(label, scriptName)
      setScriptItems(updated)
      pushLog('success', `已新增脚本并打开编辑器: ${scriptName}`)
      cancelAddScript()
    } catch (error) {
      const errMsg = `新增脚本失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setSavingScripts(false)
    }
  }

  const saveSystemIntegration = async (nextAutoStart: boolean, nextContextMenu: boolean) => {
    setSavingSystemIntegration(true)
    try {
      const result = await api.setSystemIntegration(nextAutoStart, nextContextMenu)

      setAutoStartEnabled(result.auto_start_enabled)
      setContextMenuEnabled(result.context_menu_enabled)
      pushLog(
        'success',
        `系统集成已更新: 开机自启动 ${result.auto_start_enabled ? '开启' : '关闭'}，右键菜单 ${result.context_menu_enabled ? '开启' : '关闭'}`,
      )
    } catch (error) {
      const errMsg = `系统集成设置失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setSavingSystemIntegration(false)
    }
  }

  const saveEnvConfigs = async (rows: EnvConfigItem[]) => {
    setSavingEnvConfigs(true)
    try {
      const saved = await api.setEnvironmentConfigs(toEnvPayload(rows))

      const normalized = mapEnvPayloads(saved)
      setEnvConfigs(normalized)
      envRowIdRef.current = normalized.length + 1
      pushLog(
        'success',
        `环境配置已写入 ${dataDirectoryInput || '当前数据目录'}/env_config.json`,
      )
    } catch (error) {
      const errMsg = `保存环境配置失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setSavingEnvConfigs(false)
    }
  }

  const addEnvConfigRow = async () => {
    const id = envRowIdRef.current
    envRowIdRef.current += 1
    const next = [...envConfigs, { id, name: 'CUSTOM', value: '' }]
    setEnvConfigs(next)
    await saveEnvConfigs(next)
  }

  const updateEnvConfigRow = async (id: number, patch: Partial<EnvConfigItem>) => {
    const next = envConfigs.map((item) => (item.id === id ? { ...item, ...patch } : item))
    setEnvConfigs(next)
    await saveEnvConfigs(next)
  }

  const removeEnvConfigRow = async (id: number) => {
    const next = envConfigs.filter((item) => item.id !== id)
    setEnvConfigs(next)
    await saveEnvConfigs(next)
  }

  const resolveEnvConfigRow = async (row: EnvConfigItem) => {
    setPickingEnvRowId(row.id)
    try {
      const picked = await withNativeDialog(() => api.pickEnvironmentExecutable())
      if (!picked) {
        pushLog('warn', `${row.name} 环境选择已取消`)
        return
      }

      const next = envConfigs.map((item) =>
        item.id === row.id ? { ...item, value: picked } : item,
      )
      setEnvConfigs(next)
      await saveEnvConfigs(next)
      pushLog('info', `已选择 ${row.name} 运行路径: ${picked}`)
    } catch (error) {
      const errMsg = `打开环境选择器失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setPickingEnvRowId(null)
    }
  }

  const openUserDataFolder = async () => {
    flashActionFeedback('open-user-data')
    setOpeningUserDataFolder(true)
    try {
      const folderPath = await api.openUserDataFolder()
      pushLog('info', `已打开用户数据目录: ${folderPath}`)
    } catch (error) {
      const errMsg = `打开用户数据目录失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setOpeningUserDataFolder(false)
    }
  }

  const applyDataDirectoryInfo = useCallback((info: DataDirectoryInfo) => {
    setDataDirectoryInput(info.data_root)
  }, [])

  const saveDataDirectory = async (nextRoot: string) => {
    setSavingDataDirectory(true)
    try {
      const saved = await api.setDataDirectoryRoot(nextRoot)
      applyDataDirectoryInfo(saved)
      pushLog(
        'success',
        `数据目录已更新: ${saved.data_root}${saved.using_default ? '（默认）' : ''}`,
      )
    } catch (error) {
      const errMsg = `保存数据目录失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setSavingDataDirectory(false)
    }
  }

  const pickDataDirectory = async () => {
    setPickingDataDirectory(true)
    try {
      const picked = await withNativeDialog(() => api.pickDataDirectory())
      if (!picked) {
        return
      }
      await saveDataDirectory(picked)
    } catch (error) {
      const errMsg = `打开数据目录选择器失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    } finally {
      setPickingDataDirectory(false)
    }
  }

  const openGithub = async () => {
    try {
      await api.openUrl(GITHUB_REPO_URL)
    } catch (error) {
      const errMsg = `打开 Github 仓库失败: ${String(error)}`
      pushLog('error', errMsg)
      logToFile('ERROR', errMsg)
    }
  }

  // 监听窗口失焦事件
  useEffect(() => {
    let unlistenBlur: (() => void) | undefined

    const setupBlurListener = async () => {
      unlistenBlur = await getCurrentWindow().listen('tauri://blur', () => {
        if (nativeDialogOpenRef.current) {
          return
        }
        closeIsland()
      })
    }

    void setupBlurListener()

    return () => {
      if (unlistenBlur) {
        unlistenBlur()
      }
    }
  }, [closeIsland])

  useEffect(() => {
    let unlistenTrayShow: (() => void) | undefined

    const setupTrayShowListener = async () => {
      unlistenTrayShow = await listen('tray-show-island', async () => {
        try {
          await getCurrentWindow().show()
        } catch {
          // ignore show failures
        }
        setWindowVisible(true)
        setViewMode('island')
        openIsland()
        await consumePendingStartupJob('右键触发入队')
      })
    }

    void setupTrayShowListener()

    return () => {
      if (unlistenTrayShow) {
        unlistenTrayShow()
      }
    }
  }, [consumePendingStartupJob, openIsland])

  useEffect(() => {
    if (!DEBUG_BODY_BOUNDS) {
      return
    }

    document.documentElement.classList.add('debug-body-bounds')
    document.body.classList.add('debug-body-bounds')

    return () => {
      document.documentElement.classList.remove('debug-body-bounds')
      document.body.classList.remove('debug-body-bounds')
    }
  }, [])

  useEffect(() => {
    const onPointerDown = (event: PointerEvent) => {
      markInteraction()
      if (!panelRef.current) {
        return
      }
      if (!panelRef.current.contains(event.target as Node)) {
        closeIsland()
      }
    }

    const onKeyDown = () => {
      markInteraction()
    }

    const onWheel = () => {
      markInteraction()
    }

    if (windowVisible) {
      window.addEventListener('pointerdown', onPointerDown)
      window.addEventListener('keydown', onKeyDown)
      window.addEventListener('wheel', onWheel)
    }

    return () => {
      window.removeEventListener('pointerdown', onPointerDown)
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('wheel', onWheel)
    }
  }, [closeIsland, markInteraction, windowVisible])

  useEffect(() => {
    if (!windowVisible || idleHideSeconds <= 0) {
      return
    }

    const check = window.setInterval(() => {
      if (busy || idleHideInProgressRef.current) {
        return
      }

      const limitSecs = justFinishedRunRef.current
        ? Math.min(POST_RUN_HIDE_SECONDS, idleHideSeconds)
        : idleHideSeconds
      const elapsedMs = Date.now() - lastInteractionMsRef.current
      if (elapsedMs >= limitSecs * 1000) {
        justFinishedRunRef.current = false
        void hideWindowByIdle()
      }
    }, 500)

    return () => {
      window.clearInterval(check)
    }
  }, [busy, hideWindowByIdle, idleHideSeconds, windowVisible])

  useEffect(() => () => {
    clearTimers()
  }, [clearTimers])

  useEffect(() => {
    if (!logRef.current) {
      return
    }
    logRef.current.scrollTop = logRef.current.scrollHeight
  }, [logs])

  useEffect(() => {
    if (viewMode === 'settings') {
      void api.syncMainWindowSize('settings')
      return
    }
    if (wide) {
      void api.syncMainWindowSize('expanded')
    } else {
      const timer = setTimeout(() => {
        void api.syncMainWindowSize('collapsed')
      }, 400) // Wait for shrink animation to finish before shrinking OS window
      return () => clearTimeout(timer)
    }
  }, [viewMode, wide])

  useEffect(() => {
    const loadSettings = async () => {
      try {
        const config = await api.getSystemIntegration()
        setAutoStartEnabled(config.auto_start_enabled)
        setContextMenuEnabled(config.context_menu_enabled)
      } catch (error) {
        const errMsg = `读取系统集成配置失败: ${String(error)}`
        pushLog('warn', errMsg)
        logToFile('WARN', errMsg)
      }

      try {
        const environments = await api.getEnvironmentConfigs()
        if (Array.isArray(environments) && environments.length > 0) {
          const mapped = mapEnvPayloads(environments)
          setEnvConfigs(mapped)
          envRowIdRef.current = mapped.length + 1
        }
      } catch (error) {
        const errMsg = `读取环境配置失败: ${String(error)}`
        pushLog('warn', errMsg)
        logToFile('WARN', errMsg)
      }

      try {
        const seconds = await api.getIdleHideSeconds()
        setIdleHideSeconds(seconds)
      } catch (error) {
        const errMsg = `读取自动隐藏设置失败: ${String(error)}`
        pushLog('warn', errMsg)
        logToFile('WARN', errMsg)
      }

      try {
        const info = await api.getDataDirectoryInfo()
        applyDataDirectoryInfo(info)
      } catch (error) {
        const errMsg = `读取数据目录设置失败: ${String(error)}`
        pushLog('warn', errMsg)
        logToFile('WARN', errMsg)
      }
    }

    void loadSettings()
  }, [applyDataDirectoryInfo, pushLog])

  useEffect(() => {
    if (busy || activeJob || queue.length === 0 || queuePumpLockRef.current) {
      return
    }

    queuePumpLockRef.current = true
    const [next, ...rest] = queue
    setQueue(rest)
    setActiveJob(next)
    void executeJob(next).finally(() => {
      queuePumpLockRef.current = false
    })
  }, [activeJob, busy, executeJob, queue])

  const panelVisible = showPanel || viewMode === 'settings'
  const shellWidth = wide || viewMode === 'settings' ? EXPANDED_WIDTH : COLLAPSED_WIDTH

  return (
    <main className="stage">
      <motion.section
        className="island-wrap"
        initial={{ opacity: 0, y: -24 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.45, ease: [0.22, 1, 0.36, 1] }}
      >
        <motion.div
          ref={panelRef}
          className={`island-shell ${meta.tone}`}
          animate={{ width: shellWidth }}
          transition={{ type: 'spring', stiffness: 440, damping: 34, mass: 0.62 }}
        >
          <button
            className="island-pill"
            onClick={() => {
              if (viewMode === 'settings') {
                setViewMode('island')
                closeIsland()
                return
              }

              if (showPanel || wide) {
                closeIsland()
              } else {
                openIsland()
              }
            }}
            type="button"
            aria-label={viewMode === 'settings' ? '返回主界面' : showPanel || wide ? '收起面板' : '展开面板'}
            title={viewMode === 'settings' ? '返回主界面' : showPanel || wide ? '收起面板' : '展开面板'}
          >
            <span className="dot" />
            <span className="status-text">{viewMode === 'settings' ? '设置' : statusText}</span>
            <span className="ghost">OmniIsle</span>
          </button>
          <AnimatePresence>
            {panelVisible && (
              <motion.div
                layout
                className="island-panel"
                initial={{ opacity: 0, height: 0, scale: 0.95 }}
                animate={{ opacity: 1, height: 'auto', scale: 1 }}
                exit={{ opacity: 0, height: 0, scale: 0.95 }}
                transition={{ duration: 0.2 }}
                style={{ overflow: 'hidden' }}
              >
                <div style={{ padding: '14px', position: 'relative' }}>
                  <AnimatePresence mode="popLayout" initial={false}>
                    {viewMode === 'settings' ? (
                      <motion.section
                        layout
                        key="panel-settings"
                        className="panel-settings-view"
                        initial={{ opacity: 0 }}
                        animate={{ opacity: 1 }}
                        exit={{ opacity: 0 }}
                        transition={{ duration: 0.18 }}
                      >
                        <SettingsPanel
                          autoStartEnabled={autoStartEnabled}
                          contextMenuEnabled={contextMenuEnabled}
                          idleHideSeconds={idleHideSeconds}
                          savingSystemIntegration={savingSystemIntegration}
                          savingIdleHide={savingIdleHide}
                          dataDirectoryInput={dataDirectoryInput}
                          savingDataDirectory={savingDataDirectory}
                          pickingDataDirectory={pickingDataDirectory}
                          openingUserDataFolder={openingUserDataFolder}
                          actionFeedbackKey={actionFeedbackKey}
                          envConfigs={envConfigs}
                          savingEnvConfigs={savingEnvConfigs}
                          pickingEnvRowId={pickingEnvRowId}
                          scriptItems={scriptItems}
                          savingScripts={savingScripts}
                          refreshingScripts={refreshingScripts}
                          editingScriptName={editingScriptName}
                          pendingDeleteScript={pendingDeleteScript}
                          showAddScriptForm={showAddScriptForm}
                          newScriptName={newScriptName}
                          newScriptLabel={newScriptLabel}
                          onBack={() => setViewMode('island')}
                          onSaveSystemIntegration={(autoStart, contextMenu) => {
                            void saveSystemIntegration(autoStart, contextMenu)
                          }}
                          onSaveIdleHideSeconds={(seconds) => {
                            void saveIdleHideSeconds(seconds)
                          }}
                          onOpenUserDataFolder={() => {
                            void openUserDataFolder()
                          }}
                          onPickDataDirectory={() => {
                            void pickDataDirectory()
                          }}
                          onResetDataDirectory={() => {
                            void saveDataDirectory('')
                          }}
                          onUpdateEnvRow={(id, patch) => {
                            void updateEnvConfigRow(id, patch)
                          }}
                          onResolveEnvRow={(row) => {
                            void resolveEnvConfigRow(row)
                          }}
                          onRemoveEnvRow={(id) => {
                            void removeEnvConfigRow(id)
                          }}
                          onAddEnvRow={() => {
                            void addEnvConfigRow()
                          }}
                          onRefreshScripts={() => {
                            void refreshScriptCatalog()
                          }}
                          onRunScript={queueScriptRun}
                          onEditScript={(item) => {
                            void onEditScript(item)
                          }}
                          onRequestDeleteScript={requestDeleteScript}
                          onCancelDeleteScript={cancelDeleteScript}
                          onConfirmDeleteScript={() => {
                            void confirmDeleteScript()
                          }}
                          onStartAddScript={startAddScript}
                          onCancelAddScript={cancelAddScript}
                          onAddScript={() => {
                            void onAddScript()
                          }}
                          onNewScriptNameChange={setNewScriptName}
                          onNewScriptLabelChange={setNewScriptLabel}
                          onOpenGithub={() => {
                            void openGithub()
                          }}
                        />
                      </motion.section>
                    ) : (
                      <motion.section
                        key="panel-runtime"
                        className="panel-runtime-view"
                        initial={{ opacity: 0 }}
                        animate={{ opacity: 1 }}
                        exit={{ opacity: 0 }}
                        transition={{ duration: 0.18 }}
                      >
                        <RuntimePanel
                          activeJob={activeJob}
                          queueLength={queue.length}
                          logs={logs}
                          logRef={logRef}
                          onOpenSettings={() => {
                            setViewMode('settings')
                            openIsland()
                          }}
                        />
                      </motion.section>
                    )}
                  </AnimatePresence>
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </motion.div>
      </motion.section>
    </main>
  )
}

export default App
