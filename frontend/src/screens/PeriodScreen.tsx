import { useRef, useState } from 'react'
import { InlineDeleteConfirm } from '../components/InlineDeleteConfirm'
import type { ChecklistState, DayColumn, PeriodRow } from '../types'
import { checklistKey } from '../types'
import { PeriodGrid } from '../components/PeriodGrid'

type PeriodScreenMode = 'review' | 'enter'

interface PeriodScreenProps {
  // BIZ-053: controlled Review/Enter mode (persisted). Omit both to keep the mode local (tests).
  mode?: PeriodScreenMode
  onModeChange?: (mode: PeriodScreenMode) => void
  // BIZ-063: Enter-view quarter-hour rounding toggle (persisted). Omit to keep it local (tests).
  rounding?: boolean
  onRoundingChange?: (rounding: boolean) => void
  periodLabel: string // "1 – 15 July 2026"
  days: DayColumn[]
  reviewRows: PeriodRow[] // grouped by code — virtual codes are their own rows (Review)
  enterRows: PeriodRow[] // resolved to the real code (ADR-0008) — Enter in Timesheet system
  // BIZ-070: per-day minutes tracked but off the matrix (missing a code or activity), shown in Review.
  uncategorizedByDay?: Record<number, number>
  runningCell: { key: string; day: number } | null // the live timer's cell (read-only, tinted) — Review
  // The running cell's key, resolved virtual→real (ADR-0008) so it matches `enterRows`' keys. Falls
  // back to `runningCell` when omitted (equivalent when the running entry is on a real code already).
  enterRunningCell?: { key: string; day: number } | null
  checked: ChecklistState
  onPrev: () => void // previous Timesheet period (crosses months)
  onNext: () => void // next Timesheet period
  onThis: () => void // jump back to the current Timesheet period
  onOpenCell: (rowKey: string, day: number) => void // Review: drill into a cell's entries
  onAddCell: (rowKey: string, day: number) => void // Review: click an empty cell → prefilled new entry
  onAddDay: (day: number) => void // BIZ-066: Review per-column Add → new entry prefilled with that day
  onChecklistChange: (next: ChecklistState) => void // Enter in Timesheet system: full next map (entered flags)
  onChecklistReset: () => void // Enter in Timesheet system: clear all marks for the period
}

/**
 * Unified Timesheet period screen (BIZ-007, BIZ-027): one grid, one header toggle between Review
 * (by-code mirror of the Timesheet system, `+ Add entry`, no progress bar) and Enter in Timesheet
 * system (resolved to the real code — ADR-0008 — tick-as-you-key checklist with progress bar and
 * Reset). The toggle is purely presentational state local to this screen: switching modes never
 * reloads data, it only changes which row set and controls are rendered.
 */
export function PeriodScreen({
  mode: modeProp,
  onModeChange,
  rounding: roundingProp,
  onRoundingChange,
  periodLabel,
  days,
  reviewRows,
  enterRows,
  uncategorizedByDay,
  runningCell,
  enterRunningCell = runningCell,
  checked,
  onPrev,
  onNext,
  onThis,
  onOpenCell,
  onAddCell,
  onAddDay,
  onChecklistChange,
  onChecklistReset,
}: PeriodScreenProps) {
  // Controlled when the parent supplies `mode`+`onModeChange` (persisted, BIZ-053); else local.
  const [localMode, setLocalMode] = useState<PeriodScreenMode>('review')
  const mode = modeProp ?? localMode
  const setMode = (next: PeriodScreenMode) =>
    onModeChange ? onModeChange(next) : setLocalMode(next)
  // BIZ-063: rounding toggle — controlled when the parent supplies it (persisted), else local.
  const [localRounding, setLocalRounding] = useState(false)
  const rounding = roundingProp ?? localRounding
  const setRounding = (next: boolean) =>
    onRoundingChange ? onRoundingChange(next) : setLocalRounding(next)
  const lastIndex = useRef<number | null>(null)
  const [confirmingReset, setConfirmingReset] = useState(false)

  // Column-major fill order over interactive (filled, non-weekend, non-absence, non-running) cells —
  // the natural order for entering a full day. The running cell is excluded: it isn't final until
  // the timer stops, so it can never be "entered".
  const fillOrder: string[] = []
  days.forEach((d) => {
    if (d.isWeekend || d.isAbsence) return
    enterRows.forEach((r) => {
      const isRunning = enterRunningCell?.key === r.key && enterRunningCell?.day === d.day
      if ((r.minutesByDay[d.day] || 0) > 0 && !isRunning) fillOrder.push(checklistKey(r.key, d.day))
    })
  })

  const total = fillOrder.length
  const doneCount = fillOrder.filter((k) => checked[k]).length
  const pct = total ? Math.round((doneCount / total) * 100) : 0
  const tickCount = Object.values(checked).filter(Boolean).length

  const toggleCell = (rowKey: string, day: number, mods: { shift: boolean; meta: boolean }) => {
    const key = checklistKey(rowKey, day)
    const idx = fillOrder.indexOf(key)
    const next: ChecklistState = { ...checked }

    if (mods.shift && lastIndex.current != null && idx >= 0) {
      const [a, b] = [lastIndex.current, idx].sort((x, y) => x - y)
      for (let i = a; i <= b; i++) next[fillOrder[i]] = true // vertical range → entered
    } else {
      if (next[key]) delete next[key]
      else next[key] = true // plain / ⌘-Ctrl toggle
    }
    lastIndex.current = idx
    onChecklistChange(next)
  }

  const toggleRow = (rowKey: string) => {
    const next: ChecklistState = { ...checked }
    days.forEach((d) => {
      if (d.isWeekend || d.isAbsence) return
      const isRunning = enterRunningCell?.key === rowKey && enterRunningCell?.day === d.day
      const r = enterRows.find((x) => x.key === rowKey)
      if (r && (r.minutesByDay[d.day] || 0) > 0 && !isRunning)
        next[checklistKey(rowKey, d.day)] = true
    })
    onChecklistChange(next)
  }

  return (
    <div className="wk-screen wk-period-screen">
      <div className="wk-screen-head">
        <div>
          <div className="wk-screen-title">
            Timesheet period —{' '}
            <span className="wk-accent">
              {mode === 'review' ? 'by code' : 'enter in Timesheet system'}
            </span>
          </div>
          <div className="wk-screen-sub">
            {mode === 'review'
              ? 'Your time by the code you tracked on — virtual codes shown as their own rows. Real durations; round in the Timesheet system, not here.'
              : 'Organized as the Timesheet system expects — virtual codes resolved to their real code. Tick each cell as you key it in; Shift-click for a range, ⌘/Ctrl-click to toggle one.'}
          </div>
        </div>
        <div className="wk-period-toolbar">
          <div className="wk-period wk-period--mode">
            <button
              type="button"
              className={`wk-seg${mode === 'review' ? ' is-active' : ''}`}
              title="Your time by the code you tracked on — virtual codes shown as their own rows"
              onClick={() => setMode('review')}
            >
              Review
            </button>
            <button
              type="button"
              className={`wk-seg${mode === 'enter' ? ' is-active' : ''}`}
              title="Resolved to the real code the Timesheet system expects — virtual codes merged into it"
              onClick={() => setMode('enter')}
            >
              Enter in Timesheet system
            </button>
          </div>
          <div className="wk-period-controls">
            <div className="wk-period wk-period--nav">
              <button
                type="button"
                className="wk-seg"
                onClick={onPrev}
                title="Previous Timesheet period"
              >
                ◀
              </button>
              <button
                type="button"
                className="wk-seg"
                onClick={onThis}
                title="Current Timesheet period"
              >
                Today
              </button>
              <button
                type="button"
                className="wk-seg"
                onClick={onNext}
                title="Next Timesheet period"
              >
                ▶
              </button>
            </div>
            <div className="wk-period-label">{periodLabel}</div>
            {mode === 'review' ? null : (
              <>
                <button
                  type="button"
                  className={`wk-btn-ghost${rounding ? ' is-active' : ''}`}
                  style={{ marginLeft: 'auto' }}
                  aria-pressed={rounding}
                  title="Round durations to the quarter-hour (display only — your real minutes are kept)"
                  onClick={() => setRounding(!rounding)}
                >
                  {rounding ? '¼h rounding on' : 'Round to ¼h'}
                </button>
              </>
            )}
          </div>
        </div>
      </div>

      {mode === 'enter' && (
        <div className="wk-progress-row">
          <div className="wk-progress">
            <div className="wk-progress-bar" style={{ width: `${pct}%` }} />
          </div>
          <div className="wk-progress-status">
            <span className="wk-progress-count">
              {doneCount} <span>/ {total}</span>
            </span>
            <span className="wk-progress-label">lines entered</span>
          </div>
          {/* BIZ-095: away from the rounding toggle, and two steps — clearing the period's ticks
              at close is the costliest misclick on this screen. */}
          {confirmingReset ? (
            <InlineDeleteConfirm
              prompt={`Clear ${tickCount} ${tickCount === 1 ? 'tick' : 'ticks'}?`}
              confirmLabel="Clear"
              onConfirm={() => {
                setConfirmingReset(false)
                onChecklistReset()
              }}
              onCancel={() => setConfirmingReset(false)}
              testid="checklist-reset"
            />
          ) : (
            <button
              type="button"
              className="wk-btn-ghost wk-progress-reset"
              disabled={tickCount === 0}
              title="Clear every tick of this Timesheet period"
              onClick={() => setConfirmingReset(true)}
            >
              Reset
            </button>
          )}
        </div>
      )}

      {reviewRows.length === 0 && (
        <div className="wk-modal-empty" style={{ marginBottom: 12 }}>
          Nothing tracked in this period yet — the grid fills in as you track time.
        </div>
      )}

      <div className="wk-grid-wrap">
        {mode === 'review' ? (
          <PeriodGrid
            mode="period"
            days={days}
            rows={reviewRows}
            uncategorizedByDay={uncategorizedByDay}
            runningCell={runningCell}
            onOpenCell={onOpenCell}
            onAddCell={onAddCell}
            onAddDay={onAddDay}
          />
        ) : (
          <PeriodGrid
            mode="checklist"
            days={days}
            rows={enterRows}
            checked={checked}
            runningCell={enterRunningCell}
            onToggleCell={toggleCell}
            onToggleRow={toggleRow}
            rounding={rounding}
          />
        )}
      </div>

      {mode === 'review' && (
        <div className="wk-legend">
          <span>
            <span
              className="wk-legend-swatch"
              style={{ background: 'var(--wk-weekend)', border: '1px solid var(--wk-line)' }}
            />
            Weekend
          </span>
          <span>
            <span
              className="wk-legend-swatch"
              style={{
                background:
                  'repeating-linear-gradient(45deg,#171a20,#171a20 3px,#1b1f27 3px,#1b1f27 6px)',
              }}
            />
            Absence (from the Timesheet system)
          </span>
          <span>
            <span
              className="wk-legend-swatch"
              style={{
                background: 'var(--wk-accent-soft)',
                border: '1px solid var(--wk-accent-line)',
              }}
            />
            Running now (read-only)
          </span>
          <span style={{ color: 'var(--wk-text-mid)' }}>
            Click a cell to see and edit the entries behind it.
          </span>
        </div>
      )}
    </div>
  )
}
