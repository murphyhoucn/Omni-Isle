import type { RefObject } from 'react'
import type { LogEntry, QueueJob } from '../types'

type RuntimePanelProps = {
  activeJob: QueueJob | null
  queueLength: number
  logs: LogEntry[]
  logRef: RefObject<HTMLDivElement | null>
  onOpenSettings: () => void
}

export default function RuntimePanel({
  activeJob,
  queueLength,
  logs,
  logRef,
  onOpenSettings,
}: RuntimePanelProps) {
  return (
    <>
      <button
        type="button"
        className="settings-entry panel-settings-entry"
        onClick={onOpenSettings}
        aria-label="进入设置"
        title="进入设置"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path
            fill="currentColor"
            d="M19.14 12.94a7.9 7.9 0 0 0 .05-.94c0-.32-.02-.63-.05-.94l2.03-1.58a.5.5 0 0 0 .12-.64l-1.92-3.32a.5.5 0 0 0-.6-.22l-2.39.96a7.18 7.18 0 0 0-1.63-.94l-.36-2.54a.5.5 0 0 0-.5-.42h-3.84a.5.5 0 0 0-.5.42l-.36 2.54c-.58.23-1.12.55-1.63.94l-2.39-.96a.5.5 0 0 0-.6.22L2.68 8.84a.5.5 0 0 0 .12.64l2.03 1.58c-.03.31-.05.62-.05.94 0 .32.02.63.05.94L2.8 14.52a.5.5 0 0 0-.12.64l1.92 3.32a.5.5 0 0 0 .6.22l2.39-.96c.5.39 1.05.71 1.63.94l.36 2.54a.5.5 0 0 0 .5.42h3.84a.5.5 0 0 0 .5-.42l.36-2.54c.58-.23 1.12-.55 1.63-.94l2.39.96a.5.5 0 0 0 .6-.22l1.92-3.32a.5.5 0 0 0-.12-.64l-2.03-1.58ZM12 15.5a3.5 3.5 0 1 1 0-7 3.5 3.5 0 0 1 0 7Z"
          />
        </svg>
      </button>

      <header className="panel-head">
        <h1>OmniIsle</h1>
        <p>
          {activeJob
            ? `当前执行: ${activeJob.label}`
            : queueLength > 0
              ? `等待队列: ${queueLength} 项`
              : '等待外部触发脚本任务...'}
        </p>
      </header>

      <div className="log-box" role="log" aria-live="polite" ref={logRef}>
        {logs.map((entry) => (
          <p key={entry.id} className={`log-line log-${entry.level}`}>
            <span className="log-time">{entry.at}</span>
            <span className="log-tag">{entry.level}</span>
            <span className="log-text">{entry.text}</span>
          </p>
        ))}
      </div>
    </>
  )
}
