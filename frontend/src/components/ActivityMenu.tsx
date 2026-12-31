import { useEffect, useId, useRef, useState } from 'react'
import type { KeyboardEvent as ReactKeyboardEvent } from 'react'
import type { ActivityName } from '../types'

interface ActivityMenuProps {
  codeName: string
  activities: ActivityName[]
  current: ActivityName | null
  // Change the activity of what the Timer carries now — in place, same Entry, same start.
  onPick: (activity: ActivityName) => void
  // Optional second action: close the running segment and open a new one on the same code with this
  // activity, from now. Omitted while the Timer is stopped — there is no segment to close.
  onSplit?: (activity: ActivityName) => void
}

const ITEM_SELECTOR = '[role="menuitemradio"], [role="menuitem"]'

/**
 * The activity line of the Timer chip, as a menu of the current code's other activities (BIZ-094).
 *
 * Changing only the activity used to mean opening the full Code picker and finding the same code
 * again. The menu lists just this code's activities; a click re-tags the running Entry in place. A
 * quieter "from now" action per row splits instead, for when the earlier minutes really were the
 * old activity.
 */
export function ActivityMenu({
  codeName,
  activities,
  current,
  onPick,
  onSplit,
}: ActivityMenuProps) {
  const [open, setOpen] = useState(false)
  const wrapRef = useRef<HTMLSpanElement>(null)
  const triggerRef = useRef<HTMLButtonElement>(null)
  const menuRef = useRef<HTMLDivElement>(null)
  const menuId = useId()

  const items = (): HTMLElement[] =>
    Array.from(menuRef.current?.querySelectorAll<HTMLElement>(ITEM_SELECTOR) ?? [])

  // On open, land on the checked activity so Enter on it is a no-op rather than a change.
  useEffect(() => {
    if (!open) return
    const all = items()
    const checked = all.find((el) => el.getAttribute('aria-checked') === 'true')
    ;(checked ?? all[0])?.focus()
  }, [open])

  useEffect(() => {
    if (!open) return
    const onDown = (e: MouseEvent) => {
      if (!wrapRef.current?.contains(e.target as Node)) setOpen(false)
    }
    document.addEventListener('mousedown', onDown)
    return () => document.removeEventListener('mousedown', onDown)
  }, [open])

  const close = (refocus: boolean) => {
    setOpen(false)
    if (refocus) triggerRef.current?.focus()
  }

  const choose = (action: (a: ActivityName) => void, activity: ActivityName) => {
    close(true)
    action(activity)
  }

  const onMenuKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    const all = items()
    const at = all.indexOf(document.activeElement as HTMLElement)
    const move = (index: number) => all[(index + all.length) % all.length]?.focus()
    switch (e.key) {
      case 'ArrowDown':
        e.preventDefault()
        move(at + 1)
        break
      case 'ArrowUp':
        e.preventDefault()
        move(at - 1)
        break
      case 'Home':
        e.preventDefault()
        move(0)
        break
      case 'End':
        e.preventDefault()
        move(all.length - 1)
        break
      case 'Escape':
        e.preventDefault()
        e.stopPropagation()
        close(true)
        break
      case 'Tab':
        close(false)
        break
    }
  }

  return (
    // Clicks inside never reach the chip, whose own click opens the full Code picker.
    <span className="wk-actmenu-wrap" ref={wrapRef} onClick={(e) => e.stopPropagation()}>
      <button
        ref={triggerRef}
        type="button"
        className="wk-taskchip-sub wk-taskchip-btn wk-taskchip-act"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        title="Change the activity"
        onClick={() => setOpen((o) => !o)}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault()
            setOpen(true)
          }
        }}
      >
        {current ?? 'pick an activity'}
        <span className="wk-taskchip-act-caret" aria-hidden="true">
          ▾
        </span>
      </button>
      {open && (
        <div
          ref={menuRef}
          id={menuId}
          className="wk-switch-menu wk-actmenu"
          role="menu"
          aria-label={`Activities of ${codeName}`}
          onKeyDown={onMenuKeyDown}
        >
          {activities.map((activity) => {
            const isCurrent = activity === current
            return (
              <div key={activity} className="wk-actmenu-row" role="none">
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={isCurrent}
                  tabIndex={-1}
                  className={`wk-switch-act wk-actmenu-item${isCurrent ? ' is-default' : ''}`}
                  onClick={() => (isCurrent ? close(true) : choose(onPick, activity))}
                >
                  <span className="wk-actmenu-check" aria-hidden="true">
                    {isCurrent ? '✓' : ''}
                  </span>
                  {activity}
                </button>
                {onSplit && !isCurrent && (
                  <button
                    type="button"
                    role="menuitem"
                    tabIndex={-1}
                    className="wk-switch-act wk-actmenu-split"
                    aria-label={`${activity} from now`}
                    title={`Close the current segment and continue as ${activity} from now`}
                    onClick={() => choose(onSplit, activity)}
                  >
                    from now
                  </button>
                )}
              </div>
            )
          })}
        </div>
      )}
    </span>
  )
}
