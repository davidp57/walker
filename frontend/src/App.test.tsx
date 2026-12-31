import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import App from './App'
import type { Entry, Task, Theme, TimesheetCode } from './types'
import { DEFAULT_TASK_STATES, DEFAULT_VIEW_PREFERENCES } from './types'
import * as api from './lib/api'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

/**
 * Clicks a nav destination by label, scoped to the sidebar (BIZ-033 also renders a bottom tab bar
 * with the same labels, so an unscoped query would be ambiguous).
 */
async function clickNav(label: string): Promise<void> {
  const nav = await screen.findByRole('navigation', { name: /main navigation/i })
  fireEvent.click(within(nav).getByText(label))
}

const realCode: TimesheetCode = {
  id: '1',
  number: 'N9/1042',
  label: 'MNT - PAP V4',
  name: 'Paper V4',
  color: '#5b9cf6',
  activities: [{ code: '0001', label: 'Bug fixing' }],
  isVirtual: false,
  realCodeId: null,
  realCodeNumber: null,
}

const virtualCode: TimesheetCode = {
  id: '2',
  number: 'N9/1042',
  label: 'MNT - PAP V4',
  name: 'Workday contact info',
  color: '#abcdef',
  activities: [{ code: '0001', label: 'Bug fixing' }],
  isVirtual: true,
  realCodeId: '1',
  realCodeNumber: 'N9/1042',
}

const uncategorizedEntry: Entry = {
  id: '10',
  date: new Date().toISOString().slice(0, 10),
  start: 540,
  end: 600,
  codeId: null,
  activity: null,
  description: '',
}

function mockBaseApi(codes: TimesheetCode[], entries: Entry[], theme: Theme = 'system') {
  vi.spyOn(api, 'fetchCodes').mockResolvedValue(codes)
  vi.spyOn(api, 'fetchEntriesRange').mockResolvedValue(entries)
  vi.spyOn(api, 'fetchSettings').mockResolvedValue({
    workdays: [false, true, true, true, true, true, false],
    density: 'comfortable',
    periodScheme: 'semi_monthly',
    theme,
    absences: [],
    viewPreferences: DEFAULT_VIEW_PREFERENCES,
    taskStates: DEFAULT_TASK_STATES,
  })
  vi.spyOn(api, 'fetchPeriod').mockResolvedValue({
    minutes: {},
    manual: {},
    uncategorizedByDay: {},
  })
  vi.spyOn(api, 'fetchChecklist').mockResolvedValue({})
  vi.spyOn(api, 'fetchTasks').mockResolvedValue([])
  vi.spyOn(api, 'fetchTaskTags').mockResolvedValue([])
  // BIZ-093: the Timer bar asks for its Switch blocks on boot. Stubbed empty by default so no test
  // fires a stray request whose late rejection would re-render at an unpredictable moment; the tests
  // that exercise the band override it.
  vi.spyOn(api, 'fetchSwitchTargets').mockResolvedValue([])
  // Likewise the code picker's "Likely at this time" band, which fires as soon as the picker opens:
  // unstubbed it is a real network call from jsdom, and a pending socket is exactly the kind of
  // background load that turns a 1s `findBy*` budget into a coin toss on a busy CI runner.
  vi.spyOn(api, 'fetchLikelyCodes').mockResolvedValue([])
}

function makeTask(overrides: Partial<Task> = {}): Task {
  return {
    id: '1',
    title: 'A task',
    description: '',
    status: 'todo',
    priority: null,
    dueDate: null,
    tags: [],
    codeId: null,
    recurrenceRule: null,
    createdAt: '2026-01-01T00:00:00Z',
    updatedAt: '2026-01-01T00:00:00Z',
    ...overrides,
  }
}

// Dates relative to the real clock so the assertions stay deterministic (App reads the real today).
const TODAY_ISO = new Date().toISOString().slice(0, 10)
const YESTERDAY_ISO = new Date(Date.now() - 86_400_000).toISOString().slice(0, 10)

describe('App — tracking on a virtual code (BIZ-013)', () => {
  it('categorizing an entry with a virtual code patches it with that virtual code id', async () => {
    mockBaseApi([realCode, virtualCode], [uncategorizedEntry])
    const patchEntry = vi.spyOn(api, 'patchEntry').mockResolvedValue({
      ...uncategorizedEntry,
      codeId: virtualCode.id,
      activity: 'Bug fixing',
    })

    render(<App />)

    fireEvent.click(await screen.findByText('⚑ Add code & activity'))
    // Both the real and virtual code offer the same "Bug fixing" activity — pick the virtual one.
    const activityButtons = await screen.findAllByText('Bug fixing')
    fireEvent.click(activityButtons[1])

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith(
        uncategorizedEntry.id,
        expect.objectContaining({ codeId: virtualCode.id, activity: 'Bug fixing' }),
      ),
    )
  })

  it('categorizing an entry with a real code directly is unchanged', async () => {
    mockBaseApi([realCode, virtualCode], [uncategorizedEntry])
    const patchEntry = vi.spyOn(api, 'patchEntry').mockResolvedValue({
      ...uncategorizedEntry,
      codeId: realCode.id,
      activity: 'Bug fixing',
    })

    render(<App />)

    fireEvent.click(await screen.findByText('⚑ Add code & activity'))
    const activityButtons = await screen.findAllByText('Bug fixing')
    fireEvent.click(activityButtons[0])

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith(
        uncategorizedEntry.id,
        expect.objectContaining({ codeId: realCode.id, activity: 'Bug fixing' }),
      ),
    )
  })

  it('picking a code + activity does not bring back a past comment on that code', async () => {
    // Reported by David: the last comment came back each time the code was picked, even after it
    // had been cleared. Picking a code must leave the description alone.
    const priorEntry: Entry = {
      id: '9',
      date: '2026-06-20',
      start: 540,
      end: 600,
      codeId: virtualCode.id,
      activity: 'Bug fixing',
      description: 'Filled in Workday contact details',
    }
    mockBaseApi([realCode, virtualCode], [uncategorizedEntry, priorEntry])
    const patchEntry = vi.spyOn(api, 'patchEntry').mockResolvedValue({
      ...uncategorizedEntry,
      codeId: virtualCode.id,
      activity: 'Bug fixing',
    })

    render(<App />)

    fireEvent.click(await screen.findByText('⚑ Add code & activity'))
    const activityButtons = await screen.findAllByText('Bug fixing')
    fireEvent.click(activityButtons[1])

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith(uncategorizedEntry.id, {
        codeId: virtualCode.id,
        activity: 'Bug fixing',
      }),
    )
  })

  it('changing the running Timer code keeps its description as it is', async () => {
    const running: Entry = { ...uncategorizedEntry, id: '31', date: TODAY_ISO, end: null }
    const priorEntry: Entry = {
      id: '9',
      date: '2026-06-20',
      start: 540,
      end: 600,
      codeId: virtualCode.id,
      activity: 'Bug fixing',
      description: 'Filled in Workday contact details',
    }
    mockBaseApi([realCode, virtualCode], [running, priorEntry])
    const patchEntry = vi
      .spyOn(api, 'patchEntry')
      .mockResolvedValue({ ...running, codeId: virtualCode.id, activity: 'Bug fixing' })

    const { container } = render(<App />)
    const input = await screen.findByPlaceholderText('What are you working on?')

    await act(async () => {})
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true })
    await screen.findByText('Change code')
    const picker = container.querySelector('.wk-modal--picker') as HTMLElement
    fireEvent.click(within(picker).getAllByText('Bug fixing')[1])

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith(running.id, {
        codeId: virtualCode.id,
        activity: 'Bug fixing',
      }),
    )
    expect(patchEntry.mock.calls.filter(([, patch]) => 'description' in patch)).toEqual([])
    expect(input).toHaveValue('')
  })

  it('creates a virtual code on the fly from the picker and reopens the picker to use it', async () => {
    mockBaseApi([realCode], [uncategorizedEntry])
    vi.spyOn(api, 'createVirtualCode').mockResolvedValue(virtualCode)
    const reloadedCodes = vi.spyOn(api, 'fetchCodes')

    render(<App />)

    fireEvent.click(await screen.findByText('⚑ Add code & activity'))
    fireEvent.change(await screen.findByPlaceholderText('Search code or activity…'), {
      target: { value: 'Workday contact info' },
    })
    fireEvent.click(await screen.findByText('➕ Create a new virtual code'))

    // The virtual code editor opens; reflect the newly created code once saved.
    reloadedCodes.mockResolvedValue([realCode, virtualCode])
    fireEvent.change(await screen.findByPlaceholderText('Workday contact info'), {
      target: { value: 'Workday contact info' },
    })
    fireEvent.click(screen.getByText('Save'))

    // The picker reopens automatically (design decision: "used immediately" = one more click away)
    // and now lists the freshly created virtual code.
    expect(await screen.findByText('Workday contact info')).toBeInTheDocument()
  })
})

describe('App — visible API errors and loading feedback (TEC-002)', () => {
  it('surfaces a visible error when loading entries fails, instead of silently emptying the screen', async () => {
    vi.spyOn(api, 'fetchCodes').mockResolvedValue([])
    vi.spyOn(api, 'fetchEntriesRange').mockRejectedValue(new Error('Network error'))
    vi.spyOn(api, 'fetchSettings').mockResolvedValue({
      workdays: [false, true, true, true, true, true, false],
      density: 'comfortable',
      periodScheme: 'semi_monthly',
      theme: 'system',
      absences: [],
      viewPreferences: DEFAULT_VIEW_PREFERENCES,
      taskStates: DEFAULT_TASK_STATES,
    })
    vi.spyOn(api, 'fetchPeriod').mockResolvedValue({
      minutes: {},
      manual: {},
      uncategorizedByDay: {},
    })
    vi.spyOn(api, 'fetchChecklist').mockResolvedValue({})
    vi.spyOn(api, 'fetchTasks').mockResolvedValue([])
    vi.spyOn(api, 'fetchTaskTags').mockResolvedValue([])
    vi.spyOn(api, 'fetchSwitchTargets').mockResolvedValue([])

    render(<App />)

    expect(await screen.findByRole('alert')).toHaveTextContent(/could not load/i)
  })

  it('surfaces a visible error when categorizing an entry (save) fails', async () => {
    mockBaseApi([realCode], [uncategorizedEntry])
    vi.spyOn(api, 'patchEntry').mockRejectedValue(new Error('500 Internal Server Error'))

    render(<App />)

    fireEvent.click(await screen.findByText('⚑ Add code & activity'))
    fireEvent.click(await screen.findByText('Bug fixing'))

    expect(await screen.findByRole('alert')).toHaveTextContent(/could not save/i)
  })

  it('shows loading feedback and not the empty state until entries first arrive', async () => {
    let resolveEntries: (entries: Entry[]) => void = () => {}
    vi.spyOn(api, 'fetchCodes').mockResolvedValue([])
    vi.spyOn(api, 'fetchEntriesRange').mockReturnValue(
      new Promise((resolve) => {
        resolveEntries = resolve
      }),
    )
    vi.spyOn(api, 'fetchSettings').mockResolvedValue({
      workdays: [false, true, true, true, true, true, false],
      density: 'comfortable',
      periodScheme: 'semi_monthly',
      theme: 'system',
      absences: [],
      viewPreferences: DEFAULT_VIEW_PREFERENCES,
      taskStates: DEFAULT_TASK_STATES,
    })
    vi.spyOn(api, 'fetchPeriod').mockResolvedValue({
      minutes: {},
      manual: {},
      uncategorizedByDay: {},
    })
    vi.spyOn(api, 'fetchChecklist').mockResolvedValue({})
    vi.spyOn(api, 'fetchTasks').mockResolvedValue([])
    vi.spyOn(api, 'fetchTaskTags').mockResolvedValue([])
    vi.spyOn(api, 'fetchSwitchTargets').mockResolvedValue([])

    render(<App />)

    // While the request is in flight, the empty state must not appear.
    expect(screen.queryByText('Adios, backlog.')).not.toBeInTheDocument()

    resolveEntries([])

    // Once the (empty) response resolves, the empty state is shown.
    expect(await screen.findByText('Adios, backlog.')).toBeInTheDocument()
  })
})

describe('App — uncategorized-Entry count in the shell (BIZ-010)', () => {
  it('shows a live count of uncategorized Entries and decreases it once categorized', async () => {
    const secondUncategorized: Entry = {
      ...uncategorizedEntry,
      id: '11',
      start: 600,
      end: 660,
    }
    mockBaseApi([realCode], [uncategorizedEntry, secondUncategorized])
    const fetchEntriesRange = vi.spyOn(api, 'fetchEntriesRange')
    const patchEntry = vi.spyOn(api, 'patchEntry').mockResolvedValue({
      ...uncategorizedEntry,
      codeId: realCode.id,
      activity: 'Bug fixing',
    })

    render(<App />)

    const badge = await screen.findByTestId('wk-uncategorized-badge')
    expect(badge).toHaveTextContent('2')

    // Once categorized, the reload after the patch fetches the now-categorized Entry — the badge
    // drops from 2 to 1.
    fetchEntriesRange.mockResolvedValue([
      { ...uncategorizedEntry, codeId: realCode.id, activity: 'Bug fixing' },
      secondUncategorized,
    ])
    const flags = await screen.findAllByText('⚑ Add code & activity')
    fireEvent.click(flags[0])
    const activityButtons = await screen.findAllByText('Bug fixing')
    fireEvent.click(activityButtons[0])
    await waitFor(() => expect(patchEntry).toHaveBeenCalled())

    await waitFor(() => expect(screen.getByTestId('wk-uncategorized-badge')).toHaveTextContent('1'))
  })

  it('hides the badge when there are no uncategorized Entries', async () => {
    const categorizedEntry: Entry = {
      ...uncategorizedEntry,
      codeId: realCode.id,
      activity: 'Bug fixing',
    }
    mockBaseApi([realCode], [categorizedEntry])

    render(<App />)

    await screen.findByText('Today')
    expect(screen.queryByTestId('wk-uncategorized-badge')).not.toBeInTheDocument()
  })

  it('counts a coded-but-no-activity entry as incomplete (BIZ-070)', async () => {
    const codedNoActivity: Entry = {
      ...uncategorizedEntry,
      codeId: realCode.id,
      activity: null,
    }
    mockBaseApi([realCode], [codedNoActivity])

    render(<App />)

    expect(await screen.findByTestId('wk-uncategorized-badge')).toHaveTextContent('1')
  })
})

describe('App — entry mutation safety (BIZ-011)', () => {
  const trackedEntry: Entry = {
    id: '42',
    date: '2026-06-20',
    start: 540,
    end: 600,
    codeId: realCode.id,
    activity: 'Bug fixing',
    description: 'writing spec',
  }

  it('deleting an Entry offers an undo that restores it with its fields intact', async () => {
    mockBaseApi([realCode], [trackedEntry])
    const deleteEntry = vi.spyOn(api, 'deleteEntry').mockResolvedValue(undefined)
    const createEntry = vi
      .spyOn(api, 'createEntry')
      .mockResolvedValue({ ...trackedEntry, id: '99' })

    render(<App />)

    await screen.findByText('writing spec')
    fireEvent.click(screen.getByRole('button', { name: 'Delete entry' }))

    // The Entry is removed through the existing delete endpoint straight away...
    await waitFor(() => expect(deleteEntry).toHaveBeenCalledWith('42'))

    // ...but an undo affordance is offered instead of losing it outright.
    const undoButton = await screen.findByRole('button', { name: 'Undo' })
    vi.spyOn(api, 'fetchEntriesRange').mockResolvedValue([])

    fireEvent.click(undoButton)

    // Undo restores it by recreating it (no dedicated restore endpoint) with the same fields.
    await waitFor(() =>
      expect(createEntry).toHaveBeenCalledWith({
        date: trackedEntry.date,
        start: trackedEntry.start,
        end: trackedEntry.end,
        codeId: trackedEntry.codeId,
        activity: trackedEntry.activity,
        description: trackedEntry.description,
      }),
    )
  })

  it('dismisses the undo affordance once the undo window elapses', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      mockBaseApi([realCode], [trackedEntry])
      vi.spyOn(api, 'deleteEntry').mockResolvedValue(undefined)

      render(<App />)

      await screen.findByText('writing spec')
      fireEvent.click(screen.getByRole('button', { name: 'Delete entry' }))
      await screen.findByRole('button', { name: 'Undo' })

      await act(() => vi.advanceTimersByTimeAsync(10000))

      expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument()
    } finally {
      vi.useRealTimers()
    }
  })

  it('"+ Add entry" persists nothing until Save', async () => {
    mockBaseApi([realCode], [])
    const createEntry = vi.spyOn(api, 'createEntry')

    render(<App />)

    await screen.findByText('Adios, backlog.')
    fireEvent.click(screen.getByRole('button', { name: '+ Add entry' }))

    await screen.findByText('New entry')
    expect(createEntry).not.toHaveBeenCalled()
  })

  it('"+ Add entry" followed by cancel leaves no persisted Entry', async () => {
    mockBaseApi([realCode], [])
    const createEntry = vi.spyOn(api, 'createEntry')

    render(<App />)

    await screen.findByText('Adios, backlog.')
    fireEvent.click(screen.getByRole('button', { name: '+ Add entry' }))

    const dialog = (await screen.findByText('New entry')).closest('.wk-modal') as HTMLElement
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))

    await waitFor(() => expect(screen.queryByText('New entry')).not.toBeInTheDocument())
    expect(createEntry).not.toHaveBeenCalled()
  })
})

describe('App — undo for one-click destructive actions (BIZ-095)', () => {
  it('discarding the running Timer offers an undo that brings it back as it was', async () => {
    const running: Entry = {
      id: '77',
      date: TODAY_ISO,
      start: 480,
      end: null,
      codeId: realCode.id,
      activity: 'Bug fixing',
      description: 'deep work',
      taskId: null,
    }
    mockBaseApi([realCode], [running])
    const deleteEntry = vi.spyOn(api, 'deleteEntry').mockResolvedValue(undefined)
    const startTimer = vi
      .spyOn(api, 'startTimer')
      .mockResolvedValue({ ...running, id: '78', start: 600, codeId: null, activity: null })
    const patchEntry = vi.spyOn(api, 'patchEntry').mockResolvedValue({ ...running, id: '78' })

    render(<App />)

    fireEvent.click(await screen.findByRole('button', { name: 'Discard timer' }))
    await waitFor(() => expect(deleteEntry).toHaveBeenCalledWith('77'))
    expect(await screen.findByText('Timer discarded.')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Undo' }))

    await waitFor(() => expect(startTimer).toHaveBeenCalledOnce())
    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith('78', {
        date: TODAY_ISO,
        start: 480,
        codeId: realCode.id,
        activity: 'Bug fixing',
        description: 'deep work',
        taskId: null,
      }),
    )
  })

  it('clearing the checklist offers an undo that re-ticks exactly what was ticked', async () => {
    mockBaseApi([realCode], [])
    vi.spyOn(api, 'fetchChecklist').mockResolvedValue({ '1|Bug fixing#3': true })
    const resetChecklist = vi.spyOn(api, 'resetChecklist').mockResolvedValue(undefined)
    const toggleChecklist = vi.spyOn(api, 'toggleChecklist').mockResolvedValue(undefined)

    render(<App />)

    await clickNav('Timesheet period')
    fireEvent.click(await screen.findByRole('button', { name: 'Enter in Timesheet system' }))
    fireEvent.click(await screen.findByText('Reset'))
    fireEvent.click(screen.getByTestId('checklist-reset-confirm'))

    await waitFor(() => expect(resetChecklist).toHaveBeenCalledOnce())
    expect(await screen.findByText('Checklist cleared (1 tick).')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Undo' }))

    await waitFor(() =>
      expect(toggleChecklist).toHaveBeenCalledWith(expect.any(String), {
        timesheet_code_id: 1,
        activity: 'Bug fixing',
        day: 3,
        entered: true,
      }),
    )
  })
})

describe('App — Timesheet period screen (BIZ-007)', () => {
  it('renders the unified Timesheet period screen in Review mode by default, with no Enter in Timesheet system nav item', async () => {
    mockBaseApi([realCode], [uncategorizedEntry])

    render(<App />)

    await clickNav('Timesheet period')

    expect(await screen.findByRole('button', { name: 'Review' })).toHaveClass('is-active')
    expect(
      screen.queryByText('Enter in Timesheet system', { selector: '.wk-nav-item span' }),
    ).not.toBeInTheDocument()
  })

  it("tints the running timer's cell as read-only in Enter in Timesheet system even when tracked on a virtual code (ADR-0008)", async () => {
    const today = new Date().toISOString().slice(0, 10)
    const runningEntry: Entry = {
      id: '11',
      date: today,
      start: 540,
      end: null,
      codeId: virtualCode.id,
      activity: 'Bug fixing',
      description: '',
    }
    mockBaseApi([realCode, virtualCode], [runningEntry])

    render(<App />)

    await clickNav('Timesheet period')
    fireEvent.click(await screen.findByRole('button', { name: 'Enter in Timesheet system' }))
    await screen.findAllByText('Paper V4')

    // The running entry is on the virtual code; resolved to the real code (ADR-0008) its cell must
    // still be tinted/read-only — "Timer running" title only appears on the resolved real-code row.
    // PeriodGrid (BIZ-034) renders both the table and the phone day-card list from the same data,
    // so this title can now appear twice — asserting at least one is enough for this check.
    expect((await screen.findAllByTitle('Timer running — stop it to edit')).length).toBeGreaterThan(
      0,
    )
  })
})

describe('App — start a Timer from a Task (BIZ-023)', () => {
  const task = {
    id: '7',
    title: 'Renew passport',
    description: '',
    status: 'todo' as const,
    priority: null,
    dueDate: null,
    tags: [],
    codeId: realCode.id,
    recurrenceRule: null,
    createdAt: '2026-07-01T00:00:00Z',
    updatedAt: '2026-07-01T00:00:00Z',
  }

  it('starting a Timer from a Task sets the comment to its title and prefills its code, carrying the task id', async () => {
    mockBaseApi([realCode], [])
    vi.spyOn(api, 'fetchTasks').mockResolvedValue([task])
    const switchTimer = vi.spyOn(api, 'switchTimer').mockResolvedValue({
      id: '20',
      date: new Date().toISOString().slice(0, 10),
      start: 540,
      end: null,
      codeId: realCode.id,
      activity: 'Bug fixing',
      description: task.title,
      taskId: task.id,
    })

    render(<App />)

    await clickNav('Tasks')
    fireEvent.click(await screen.findByTestId('wk-task-start-7'))

    // The picker opens scoped to the task's code — only its activity remains to be picked.
    fireEvent.click(await screen.findByText('Bug fixing'))

    await waitFor(() =>
      expect(switchTimer).toHaveBeenCalledWith(
        expect.objectContaining({
          codeId: realCode.id,
          activity: 'Bug fixing',
          description: task.title,
          taskId: task.id,
        }),
      ),
    )
  })

  it('shows Complete alongside Stop once the running Timer is linked to a task, and completing it calls completeTimer', async () => {
    const runningTaskEntry: Entry = {
      id: '20',
      date: new Date().toISOString().slice(0, 10),
      start: 540,
      end: null,
      codeId: realCode.id,
      activity: 'Bug fixing',
      description: task.title,
      taskId: task.id,
    }
    mockBaseApi([realCode], [runningTaskEntry])
    vi.spyOn(api, 'fetchTasks').mockResolvedValue([{ ...task, status: 'in_progress' }])
    const completeTimer = vi.spyOn(api, 'completeTimer').mockResolvedValue({
      ...runningTaskEntry,
      end: 600,
    })
    vi.spyOn(api, 'patchEntry').mockResolvedValue(runningTaskEntry)

    render(<App />)

    const completeButton = await screen.findByRole('button', { name: 'Complete' })
    fireEvent.click(completeButton)

    await waitFor(() => expect(completeTimer).toHaveBeenCalledTimes(1))
  })
})

describe('App — configurable Timesheet period scheme (BIZ-027)', () => {
  it('changing the period scheme in Settings reshapes the Timesheet period view immediately', async () => {
    mockBaseApi([realCode], [])
    const fetchPeriod = vi.spyOn(api, 'fetchPeriod')
    vi.spyOn(api, 'updateSettings').mockResolvedValue({
      workdays: [false, true, true, true, true, true, false],
      density: 'comfortable',
      periodScheme: 'monthly',
      theme: 'system',
      absences: [],
      viewPreferences: DEFAULT_VIEW_PREFERENCES,
      taskStates: DEFAULT_TASK_STATES,
    })

    render(<App />)

    await clickNav('Settings')
    await waitFor(() => expect(fetchPeriod).toHaveBeenCalled())
    const callsBeforeChange = fetchPeriod.mock.calls.length

    fireEvent.click(await screen.findByRole('radio', { name: 'Monthly' }))

    // The period view recomputes with no reload: a fresh grid fetch fires for the new scheme.
    await waitFor(() => expect(fetchPeriod.mock.calls.length).toBeGreaterThan(callsBeforeChange))

    await clickNav('Timesheet period')

    // A full calendar month's worth of columns now render (semi-monthly would cap at 15/16).
    const dayHeaders = document.querySelectorAll('.wk-day-num')
    expect(dayHeaders.length).toBeGreaterThan(16)
  })

  it('persists the chosen period scheme via updateSettings', async () => {
    mockBaseApi([realCode], [])
    vi.spyOn(api, 'fetchPeriod').mockResolvedValue({
      minutes: {},
      manual: {},
      uncategorizedByDay: {},
    })
    const updateSettings = vi.spyOn(api, 'updateSettings').mockResolvedValue({
      workdays: [false, true, true, true, true, true, false],
      density: 'comfortable',
      periodScheme: 'weekly',
      theme: 'system',
      absences: [],
      viewPreferences: DEFAULT_VIEW_PREFERENCES,
      taskStates: DEFAULT_TASK_STATES,
    })

    render(<App />)

    await clickNav('Settings')
    fireEvent.click(await screen.findByRole('radio', { name: 'Weekly' }))

    await waitFor(() =>
      expect(updateSettings).toHaveBeenCalledWith(
        [false, true, true, true, true, true, false],
        'comfortable',
        'weekly',
        'system',
      ),
    )
  })
})

describe('App — theme preference applied to the document (BIZ-032)', () => {
  const matchMediaMock = (matches: boolean) => {
    const listeners = new Set<() => void>()
    const mql = {
      matches,
      media: '(prefers-color-scheme: dark)',
      addEventListener: (_event: string, listener: () => void) => listeners.add(listener),
      removeEventListener: (_event: string, listener: () => void) => listeners.delete(listener),
    }
    vi.stubGlobal('matchMedia', vi.fn().mockReturnValue(mql as unknown as MediaQueryList))
    return {
      setMatches: (value: boolean) => {
        mql.matches = value
      },
      fire: () => listeners.forEach((l) => l()),
    }
  }

  afterEach(() => {
    vi.unstubAllGlobals()
    delete document.documentElement.dataset.theme
    window.localStorage.clear()
  })

  it('sets data-theme="dark" when the stored preference is "dark"', async () => {
    matchMediaMock(false)
    mockBaseApi([realCode], [], 'dark')

    render(<App />)

    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'))
  })

  it('sets data-theme="light" when the stored preference is "light"', async () => {
    matchMediaMock(true)
    mockBaseApi([realCode], [], 'light')

    render(<App />)

    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'))
  })

  it('resolves "system" to "dark" when the OS prefers dark', async () => {
    matchMediaMock(true)
    mockBaseApi([realCode], [], 'system')

    render(<App />)

    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'))
  })

  it('resolves "system" to "light" when the OS prefers light', async () => {
    matchMediaMock(false)
    mockBaseApi([realCode], [], 'system')

    render(<App />)

    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'))
  })

  it('updates the rendered theme live when the OS preference changes while "system" is selected', async () => {
    const media = matchMediaMock(false)
    mockBaseApi([realCode], [], 'system')

    render(<App />)

    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'))

    // Flip the OS preference to dark and fire the mocked media-query change listener.
    media.setMatches(true)
    media.fire()

    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'))
  })

  // Regression: the theme-applying effect runs on first render, before `fetchSettings` resolves.
  // With a hardcoded "system" starting state, an explicit "light" preference on an OS that prefers
  // dark would flash dark for one render, then correct itself once settings loaded — exactly the
  // flash BIZ-032's acceptance criteria rule out. Seeding `theme` state from the cached preference
  // (written by a previous visit) avoids that window entirely.
  it('never renders the wrong theme while settings are still loading, using the cached preference', async () => {
    matchMediaMock(true) // OS prefers dark
    window.localStorage.setItem('wk-last-theme-preference', 'light')
    vi.spyOn(api, 'fetchCodes').mockResolvedValue([realCode])
    vi.spyOn(api, 'fetchEntriesRange').mockResolvedValue([])
    vi.spyOn(api, 'fetchPeriod').mockResolvedValue({
      minutes: {},
      manual: {},
      uncategorizedByDay: {},
    })
    vi.spyOn(api, 'fetchChecklist').mockResolvedValue({})
    vi.spyOn(api, 'fetchTasks').mockResolvedValue([])
    vi.spyOn(api, 'fetchTaskTags').mockResolvedValue([])
    vi.spyOn(api, 'fetchSwitchTargets').mockResolvedValue([])
    // `fetchSettings` deliberately never resolves in this test — it stands in for the real network
    // delay the effect above must survive without ever painting the wrong theme in between.
    vi.spyOn(api, 'fetchSettings').mockReturnValue(new Promise(() => {}))

    render(<App />)

    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'))
  })
})

describe('App — SSO sign-in gate (BIZ-029 frontend)', () => {
  it('renders the app directly when auth_mode is none (default)', async () => {
    mockBaseApi([realCode], [])
    vi.spyOn(api, 'fetchHealth').mockResolvedValue({ authMode: 'none', ssoProviders: [] })
    vi.spyOn(api, 'fetchUser').mockResolvedValue({ username: 'me', name: null })

    render(<App />)

    expect(await screen.findByPlaceholderText('What are you working on?')).toBeInTheDocument()
    expect(screen.queryByText('Sign in to continue.')).not.toBeInTheDocument()
  })

  it('renders the app when auth_mode is sso and the session is already valid', async () => {
    mockBaseApi([realCode], [])
    vi.spyOn(api, 'fetchHealth').mockResolvedValue({ authMode: 'sso', ssoProviders: ['google'] })
    vi.spyOn(api, 'fetchUser').mockResolvedValue({ username: 'alice@acme.com', name: null })

    render(<App />)

    expect(await screen.findByPlaceholderText('What are you working on?')).toBeInTheDocument()
  })

  it('shows a sign-in screen when auth_mode is sso and there is no session', async () => {
    vi.spyOn(api, 'fetchHealth').mockResolvedValue({
      authMode: 'sso',
      ssoProviders: ['google', 'microsoft'],
    })
    vi.spyOn(api, 'fetchUser').mockRejectedValue(
      new api.ApiError('401 Unauthorized for /api/user', 401),
    )
    const fetchCodes = vi.spyOn(api, 'fetchCodes')

    render(<App />)

    expect(await screen.findByText('Sign in to continue.')).toBeInTheDocument()
    const google = screen.getByRole('link', { name: 'Continue with Google' })
    expect(google).toHaveAttribute('href', '/api/auth/login/google')
    expect(screen.getByRole('link', { name: 'Continue with Microsoft' })).toHaveAttribute(
      'href',
      '/api/auth/login/microsoft',
    )
    expect(screen.queryByRole('link', { name: 'Continue with Apple' })).not.toBeInTheDocument()
    expect(screen.queryByPlaceholderText('What are you working on?')).not.toBeInTheDocument()
    // The rest of the app never even mounts while a sign-in is required.
    expect(fetchCodes).not.toHaveBeenCalled()
  })

  it('falls through to the app if the health check itself fails (e.g. a network hiccup)', async () => {
    mockBaseApi([realCode], [])
    vi.spyOn(api, 'fetchHealth').mockRejectedValue(new Error('network error'))
    vi.spyOn(api, 'fetchUser').mockResolvedValue({ username: 'me', name: null })

    render(<App />)

    expect(await screen.findByPlaceholderText('What are you working on?')).toBeInTheDocument()
  })
})

describe('App — editing the running Timer (BIZ-058)', () => {
  const otherCode: TimesheetCode = {
    id: '3',
    number: 'N9/2000',
    label: 'MNT - OTHER',
    name: 'Other project',
    color: '#3fb68b',
    activities: [{ code: '0002', label: 'Design' }],
    isVirtual: false,
    realCodeId: null,
    realCodeNumber: null,
  }

  it("lists a day's entries newest-first, oldest last (BIZ-060)", async () => {
    const today = new Date().toISOString().slice(0, 10)
    const older: Entry = {
      id: '1',
      date: today,
      start: 540, // 09:00
      end: 570,
      codeId: realCode.id,
      activity: 'Bug fixing',
      description: 'older one',
    }
    const newer: Entry = {
      id: '2',
      date: today,
      start: 600, // 10:00
      end: 630,
      codeId: realCode.id,
      activity: 'Bug fixing',
      description: 'newer one',
    }
    mockBaseApi([realCode], [older, newer])

    render(<App />)

    const descriptions = await screen.findAllByText(/^(older one|newer one)$/)
    expect(descriptions.map((d) => d.textContent)).toEqual(['newer one', 'older one'])
  })

  it('changing the code on a categorized running Timer edits the entry in place, not a switch', async () => {
    const runningEntry: Entry = {
      id: '30',
      date: new Date().toISOString().slice(0, 10),
      start: 540,
      end: null,
      codeId: realCode.id,
      activity: 'Bug fixing',
      description: 'writing spec',
    }
    mockBaseApi([realCode, otherCode], [runningEntry])
    const patchEntry = vi
      .spyOn(api, 'patchEntry')
      .mockResolvedValue({ ...runningEntry, codeId: otherCode.id, activity: 'Design' })
    const switchTimer = vi.spyOn(api, 'switchTimer')

    render(<App />)
    await screen.findByPlaceholderText('What are you working on?')

    // Open the code picker for the running timer and pick a different code's activity.
    // Flush the pending boot resolutions (and the passive effect registering the global key
    // listener) before firing the shortcut, so a late re-render cannot race the picker mount —
    // the same guard as App.keyboard.test.tsx, and the same flake it was written for.
    await act(async () => {})
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true })
    fireEvent.click(await screen.findByText('Design'))

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith(
        '30',
        expect.objectContaining({ codeId: otherCode.id, activity: 'Design' }),
      ),
    )
    // In place — the running entry is corrected, no new segment opened.
    expect(switchTimer).not.toHaveBeenCalled()
  })
})

// BIZ-085 — the running Entry, not the Timer bar's draft, owns its categorization. Reported by
// Julien: setting the code from the Activity list left the chip stale and Stop wiped the code.
describe('App — the running entry owns its categorization (BIZ-085)', () => {
  const runningUncategorized: Entry = {
    id: '11',
    date: TODAY_ISO,
    start: 540,
    end: null,
    codeId: null,
    activity: null,
    description: '',
  }
  const runningCategorized: Entry = {
    ...runningUncategorized,
    codeId: realCode.id,
    activity: 'Bug fixing',
  }

  /** Mock the API so a successful patch is reflected by the next entries reload, as the server would. */
  function mockLiveEntries(initial: Entry[]) {
    let current = initial
    vi.spyOn(api, 'fetchEntriesRange').mockImplementation(async () => current)
    const patchEntry = vi.spyOn(api, 'patchEntry').mockImplementation(async (id, patch) => {
      current = current.map((e) => (e.id === id ? { ...e, ...patch } : e))
      return current.find((e) => e.id === id) as Entry
    })
    return patchEntry
  }

  const timerChip = (container: HTMLElement): string =>
    container.querySelector('.wk-timerbar .wk-taskchip-main')?.textContent ?? ''

  it('categorizing the running entry from the Activity list updates the Timer chip', async () => {
    mockBaseApi([realCode], [runningUncategorized])
    mockLiveEntries([runningUncategorized])

    const { container } = render(<App />)
    await screen.findByPlaceholderText('What are you working on?')
    expect(timerChip(container)).toBe('Uncategorized')

    fireEvent.click(await screen.findByText('⚑ Add code & activity'))
    fireEvent.click(await screen.findByText('Bug fixing'))

    await waitFor(() => expect(timerChip(container)).toBe('Paper V4'))
  })

  it('stopping afterwards never nulls the code the Activity list just set', async () => {
    mockBaseApi([realCode], [runningUncategorized])
    const patchEntry = mockLiveEntries([runningUncategorized])
    const stopTimer = vi.spyOn(api, 'stopTimer').mockResolvedValue(runningCategorized)

    render(<App />)
    await screen.findByPlaceholderText('What are you working on?')

    fireEvent.click(await screen.findByText('⚑ Add code & activity'))
    fireEvent.click(await screen.findByText('Bug fixing'))
    await waitFor(() => expect(patchEntry).toHaveBeenCalled())

    fireEvent.click(await screen.findByRole('button', { name: 'Stop' }))

    await waitFor(() => expect(stopTimer).toHaveBeenCalled())
    // The regression: Stop used to push the stale draft, whose codeId was null.
    const nulled = patchEntry.mock.calls.filter(([, patch]) => patch.codeId === null)
    expect(nulled).toEqual([])
  })

  it('Enter on the bar while running saves the description onto the running entry (list shows it)', async () => {
    // Reported by David: typing a comment while the Timer runs and pressing Enter did nothing —
    // the Activity list kept showing "—" until Stop.
    mockBaseApi([realCode], [runningCategorized])
    const patchEntry = mockLiveEntries([runningCategorized])

    render(<App />)
    const input = await screen.findByPlaceholderText('What are you working on?')
    fireEvent.change(input, { target: { value: 'New product assessment' } })
    fireEvent.keyDown(input, { key: 'Enter' })

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith('11', { description: 'New product assessment' }),
    )
    expect(await screen.findByText('New product assessment')).toBeInTheDocument()
    expect(input).toHaveValue('New product assessment')
  })

  it('after Enter saved it, the bar mirrors the entry again — Stop does not re-push the text', async () => {
    mockBaseApi([realCode], [runningCategorized])
    const patchEntry = mockLiveEntries([runningCategorized])
    const stopTimer = vi.spyOn(api, 'stopTimer').mockResolvedValue(runningCategorized)

    render(<App />)
    const input = await screen.findByPlaceholderText('What are you working on?')
    fireEvent.change(input, { target: { value: 'New product assessment' } })
    fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(patchEntry).toHaveBeenCalledTimes(1))
    await screen.findByText('New product assessment')

    fireEvent.click(await screen.findByRole('button', { name: 'Stop' }))

    await waitFor(() => expect(stopTimer).toHaveBeenCalled())
    expect(patchEntry).toHaveBeenCalledTimes(1)
  })

  it('leaving the bar while running saves the description onto the running entry', async () => {
    mockBaseApi([realCode], [runningCategorized])
    const patchEntry = mockLiveEntries([runningCategorized])

    render(<App />)
    const input = await screen.findByPlaceholderText('What are you working on?')
    fireEvent.change(input, { target: { value: 'New product assessment' } })
    fireEvent.blur(input)

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith('11', { description: 'New product assessment' }),
    )
    expect(await screen.findByText('New product assessment')).toBeInTheDocument()
  })

  it('Enter then leaving the bar sends the description once', async () => {
    mockBaseApi([realCode], [runningCategorized])
    const patchEntry = mockLiveEntries([runningCategorized])

    render(<App />)
    const input = await screen.findByPlaceholderText('What are you working on?')
    fireEvent.change(input, { target: { value: 'New product assessment' } })
    fireEvent.keyDown(input, { key: 'Enter' })
    fireEvent.blur(input)

    await screen.findByText('New product assessment')
    expect(patchEntry).toHaveBeenCalledTimes(1)
  })

  it('clicking Stop (which blurs the bar first) sends the description once', async () => {
    mockBaseApi([realCode], [runningCategorized])
    const patchEntry = mockLiveEntries([runningCategorized])
    const stopTimer = vi.spyOn(api, 'stopTimer').mockResolvedValue(runningCategorized)

    render(<App />)
    const input = await screen.findByPlaceholderText('What are you working on?')
    fireEvent.change(input, { target: { value: 'New product assessment' } })
    fireEvent.blur(input)
    fireEvent.click(screen.getByRole('button', { name: 'Stop' }))

    await waitFor(() => expect(stopTimer).toHaveBeenCalled())
    expect(patchEntry).toHaveBeenCalledTimes(1)
    expect(patchEntry).toHaveBeenCalledWith('11', { description: 'New product assessment' })
  })

  it('a description typed on the bar still reaches the entry on Stop', async () => {
    mockBaseApi([realCode], [runningCategorized])
    const patchEntry = mockLiveEntries([runningCategorized])
    const stopTimer = vi.spyOn(api, 'stopTimer').mockResolvedValue(runningCategorized)

    render(<App />)
    const input = await screen.findByPlaceholderText('What are you working on?')
    fireEvent.change(input, { target: { value: 'writing spec' } })

    fireEvent.click(await screen.findByRole('button', { name: 'Stop' }))

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith('11', { description: 'writing spec' }),
    )
    await waitFor(() => expect(stopTimer).toHaveBeenCalled())
  })

  it('stopping does not blank a description written from another surface', async () => {
    // Found while verifying in the browser: a description can be written onto the running entry from
    // another surface (the Activity list). The bar's buffer knows nothing about it, so a "push if it
    // differs" rule would blank it on Stop — the same data loss, just moved to another field.
    const withDescription: Entry = { ...runningCategorized, description: 'from the list' }
    mockBaseApi([realCode], [withDescription])
    const patchEntry = mockLiveEntries([withDescription])
    const stopTimer = vi.spyOn(api, 'stopTimer').mockResolvedValue(withDescription)

    render(<App />)
    await screen.findByPlaceholderText('What are you working on?')

    fireEvent.click(await screen.findByRole('button', { name: 'Stop' }))

    await waitFor(() => expect(stopTimer).toHaveBeenCalled())
    const blanked = patchEntry.mock.calls.filter(([, patch]) => patch.description === '')
    expect(blanked).toEqual([])
  })

  // BIZ-093: found while verifying the Switch blocks in a browser. `resetDraft` clears the
  // "the user typed this" flag, so reading it *after* the reset always answered no and the typed
  // description vanished with the segment it described.
  it('keeps a description typed on the bar when a Switch block closes the running segment', async () => {
    const blockCode: TimesheetCode = {
      id: '3',
      number: 'N9/2000',
      label: 'MNT - OTHER',
      name: 'Other project',
      color: '#3fb68b',
      activities: [{ code: '0002', label: 'Design' }],
      isVirtual: false,
      realCodeId: null,
      realCodeNumber: null,
    }
    mockBaseApi([realCode, blockCode], [runningCategorized])
    const patchEntry = mockLiveEntries([runningCategorized])
    vi.spyOn(api, 'fetchSwitchTargets').mockResolvedValue([
      {
        codeId: blockCode.id,
        codeNumber: blockCode.number,
        codeName: blockCode.name,
        color: blockCode.color,
        activity: 'Design',
        activities: ['Design'],
      },
    ])
    const switchTimer = vi.spyOn(api, 'switchTimer').mockResolvedValue(runningCategorized)

    render(<App />)
    const input = await screen.findByPlaceholderText('What are you working on?')
    fireEvent.change(input, { target: { value: 'reviewing the specs' } })

    fireEvent.click(await screen.findByRole('button', { name: /Other project/ }))

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith('11', { description: 'reviewing the specs' }),
    )
    // The new segment starts blank — a block carries no description of its own.
    await waitFor(() =>
      expect(switchTimer).toHaveBeenCalledWith(
        expect.objectContaining({ codeId: blockCode.id, activity: 'Design', description: '' }),
      ),
    )
  })

  // BIZ-094: "from now" in the chip's activity menu — same code, other activity, new segment.
  it('"from now" closes the running segment and continues with the other activity and the same description', async () => {
    const multi: TimesheetCode = {
      ...realCode,
      activities: [
        { code: '0001', label: 'Bug fixing' },
        { code: '0002', label: 'Design' },
      ],
    }
    const withDescription: Entry = { ...runningCategorized, description: 'writing spec' }
    mockBaseApi([multi], [withDescription])
    const patchEntry = mockLiveEntries([withDescription])
    const switchTimer = vi.spyOn(api, 'switchTimer').mockResolvedValue(withDescription)

    render(<App />)
    await screen.findByPlaceholderText('What are you working on?')
    fireEvent.click(await screen.findByRole('button', { name: /^Bug fixing/ }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Design from now' }))

    await waitFor(() =>
      expect(switchTimer).toHaveBeenCalledWith(
        expect.objectContaining({
          codeId: multi.id,
          activity: 'Design',
          description: 'writing spec',
        }),
      ),
    )
    expect(patchEntry).not.toHaveBeenCalled()
  })

  it('picking an activity in the chip menu edits the running entry in place', async () => {
    const multi: TimesheetCode = {
      ...realCode,
      activities: [
        { code: '0001', label: 'Bug fixing' },
        { code: '0002', label: 'Design' },
      ],
    }
    mockBaseApi([multi], [runningCategorized])
    const patchEntry = mockLiveEntries([runningCategorized])
    const switchTimer = vi.spyOn(api, 'switchTimer')

    render(<App />)
    await screen.findByPlaceholderText('What are you working on?')
    fireEvent.click(await screen.findByRole('button', { name: /^Bug fixing/ }))
    fireEvent.click(screen.getByRole('menuitemradio', { name: 'Design' }))

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith('11', { codeId: multi.id, activity: 'Design' }),
    )
    expect(switchTimer).not.toHaveBeenCalled()
  })

  it('reports a failure to carry the picked code, instead of pretending it stuck', async () => {
    mockBaseApi([realCode], [])
    vi.spyOn(api, 'fetchEntriesRange').mockResolvedValue([])
    vi.spyOn(api, 'startTimer').mockResolvedValue(runningUncategorized)
    vi.spyOn(api, 'patchEntry').mockRejectedValue(new Error('500 Internal Server Error'))

    render(<App />)
    await screen.findByPlaceholderText('What are you working on?')

    // Flush the pending boot resolutions (and the passive effect registering the global key

    // listener) before firing the shortcut, so a late re-render cannot race the picker mount —

    // the same guard as App.keyboard.test.tsx, and the same flake it was written for.

    await act(async () => {})

    fireEvent.keyDown(window, { key: 'k', ctrlKey: true })
    fireEvent.click(await screen.findByText('Bug fixing'))
    fireEvent.click(screen.getByRole('button', { name: 'Start' }))

    expect(await screen.findByRole('alert')).toHaveTextContent(/could not be saved/i)
  })

  it('a code picked before Start is carried onto the new entry', async () => {
    mockBaseApi([realCode], [])
    mockLiveEntries([])
    const patchEntry = vi.spyOn(api, 'patchEntry').mockResolvedValue(runningCategorized)
    vi.spyOn(api, 'startTimer').mockResolvedValue(runningUncategorized)

    render(<App />)
    await screen.findByPlaceholderText('What are you working on?')

    // Pick a code while stopped, then Start.
    // Flush the pending boot resolutions (and the passive effect registering the global key
    // listener) before firing the shortcut, so a late re-render cannot race the picker mount —
    // the same guard as App.keyboard.test.tsx, and the same flake it was written for.
    await act(async () => {})
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true })
    fireEvent.click(await screen.findByText('Bug fixing'))
    fireEvent.click(screen.getByRole('button', { name: 'Start' }))

    await waitFor(() =>
      expect(patchEntry).toHaveBeenCalledWith(
        runningUncategorized.id,
        expect.objectContaining({ codeId: realCode.id, activity: 'Bug fixing' }),
      ),
    )
  })
})

describe('App — task due dates nav badge (BIZ-062)', () => {
  it('badges the Tasks nav with the overdue/due-today count, excluding done', async () => {
    mockBaseApi([], [])
    vi.spyOn(api, 'fetchTasks').mockResolvedValue([
      makeTask({ id: '1', dueDate: YESTERDAY_ISO, status: 'todo' }), // overdue
      makeTask({ id: '2', dueDate: TODAY_ISO, status: 'todo' }), // due today
      makeTask({ id: '3', dueDate: YESTERDAY_ISO, status: 'done' }), // done — excluded
    ])

    render(<App />)

    await waitFor(() => expect(screen.getByTestId('wk-tasks-due-badge')).toHaveTextContent('2'))
  })

  it('shows no badge (and no startup toast) when nothing is overdue or due today', async () => {
    mockBaseApi([], [])
    vi.spyOn(api, 'fetchTasks').mockResolvedValue([
      makeTask({ id: '1', dueDate: null }),
      makeTask({ id: '2', dueDate: YESTERDAY_ISO, status: 'done' }), // done — never flagged
    ])

    render(<App />)
    await screen.findByRole('navigation', { name: /main navigation/i })
    await act(async () => {})

    expect(screen.queryByRole('status')).not.toBeInTheDocument()
    expect(screen.queryByTestId('wk-tasks-due-badge')).not.toBeInTheDocument()
  })
})

describe('App — code picker stacks above the Timesheet-period cell modal (TEC-009)', () => {
  it('opens the Categorize picker after the cell modal in the DOM so it renders on top', async () => {
    const categorized: Entry = {
      id: '20',
      date: TODAY_ISO,
      start: 540,
      end: 600, // 1:00, categorized on the real code
      codeId: realCode.id,
      activity: 'Bug fixing',
      description: '',
    }
    mockBaseApi([realCode], [categorized])
    // Key the cell by today's day-of-month so it lands in the current period column whichever half of
    // the month the suite runs in (the grid only renders the active period's days).
    vi.spyOn(api, 'fetchPeriod').mockResolvedValue({
      minutes: { '1|Bug fixing': { [new Date().getDate()]: 60 } },
      manual: {},
      uncategorizedByDay: {},
    })

    render(<App />)
    await clickNav('Timesheet period')

    // Drill into the filled cell → the cell-entries modal.
    const cell = (await screen.findAllByText('1:00'))
      .map((el) => el.closest('td.wk-cell'))
      .find((td): td is HTMLTableCellElement => td !== null)
    expect(cell).toBeTruthy()
    fireEvent.click(cell!)

    // The cell modal is titled "<code> · <activity> · <day>".
    const cellModalTitle = await screen.findByText(/Paper V4 · Bug fixing ·/)
    const cellOverlay = cellModalTitle.closest('.wk-overlay')
    expect(cellOverlay).toBeTruthy()

    // Click the entry's code to open the Categorize picker (both modals now open at once).
    fireEvent.click(cellOverlay!.querySelector('.wk-code-cell') as HTMLElement)

    // Shared z-index means DOM order decides stacking: the picker must come AFTER the cell modal.
    const pickerOverlay = (await screen.findByText('Categorize entry')).closest('.wk-overlay')
    expect(pickerOverlay).toBeTruthy()
    expect(
      cellOverlay!.compareDocumentPosition(pickerOverlay!) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy()
  })

  it('hides backing-only codes from the Code catalog, keeping the virtual they back (BIZ-075)', async () => {
    const backing: TimesheetCode = {
      ...realCode,
      id: '3',
      name: 'Hidden backing',
      backingOnly: true,
    }
    const virtualOnBacking: TimesheetCode = {
      ...virtualCode,
      id: '4',
      name: 'My sub-project',
      realCodeId: '3',
    }
    mockBaseApi([backing, virtualOnBacking], [])
    render(<App />)

    await clickNav('Code catalog')

    // The virtual code is a first-class catalog entry; its hidden backing is not shown.
    expect(await screen.findByText('My sub-project')).toBeInTheDocument()
    expect(screen.queryByText('Hidden backing')).not.toBeInTheDocument()
  })

  // TEC-016 — the client only knows the loaded date window, so it must not decide that entries block
  // a deletion. Only virtual children do; everything else goes to the server (BIZ-088).
  it('offers Delete for a code whose entries all fall outside the loaded window', async () => {
    // No entries loaded at all — the state the SPA is in for a code only used months ago.
    mockBaseApi([realCode], [])
    render(<App />)

    await clickNav('Code catalog')
    fireEvent.click(await screen.findByTestId('wk-catalog-delete-1'))

    expect(screen.getByTestId('wk-catalog-delete-1-confirm')).toBeInTheDocument()
  })

  // BIZ-090 — the whole point of retiring a code is that it stops being offered. It must still reach
  // the catalog (behind its toggle), so this is exactly the invariant a shared `visibleCodes` breaks.
  it('keeps a retired code out of the code picker while leaving it in the catalog', async () => {
    const retired: TimesheetCode = { ...realCode, id: '9', name: 'Closed project', obsolete: true }
    mockBaseApi([realCode, retired], [uncategorizedEntry])
    render(<App />)

    await clickNav('Code catalog')
    fireEvent.click(await screen.findByRole('button', { name: 'Retired (1)' }))
    expect(await screen.findByText('Closed project')).toBeInTheDocument()

    await clickNav('Activity')
    fireEvent.click(await screen.findByText('pick a code'))

    await screen.findByText('Paper V4')
    expect(screen.queryByText('Closed project')).not.toBeInTheDocument()
  })

  it('keeps Delete out of reach — and says why — when virtual codes point at the code', async () => {
    mockBaseApi([realCode, virtualCode], [])
    render(<App />)

    await clickNav('Code catalog')

    const remove = await screen.findByTestId('wk-catalog-delete-1')
    expect(remove).toBeDisabled()
    expect(remove).toHaveAttribute('title', expect.stringContaining('delete those first'))
  })
})

describe('App — a Timer still running from an earlier day (BIZ-091)', () => {
  const staleRunning: Entry = {
    id: '168',
    date: YESTERDAY_ISO,
    start: 600,
    end: null,
    codeId: realCode.id,
    activity: 'Bug fixing',
    description: '',
    source: 'timer',
  }

  it('asks for the real end time instead of closing it with today’s minute', async () => {
    mockBaseApi([realCode], [staleRunning])
    const patchEntry = vi.spyOn(api, 'patchEntry').mockResolvedValue({ ...staleRunning, end: 1050 })

    render(<App />)

    fireEvent.change(await screen.findByPlaceholderText('1730'), { target: { value: '1730' } })
    fireEvent.click(screen.getByRole('button', { name: /set the end time/i }))

    await waitFor(() => expect(patchEntry).toHaveBeenCalledWith('168', { end: 1050 }))
  })

  it('leaves a Timer started today alone', async () => {
    mockBaseApi([realCode], [{ ...staleRunning, date: TODAY_ISO }])

    render(<App />)

    await screen.findByText(/most recent first/i)
    expect(screen.queryByPlaceholderText('1730')).toBeNull()
  })

  it('can be postponed, and then stays out of the way', async () => {
    mockBaseApi([realCode], [staleRunning])

    render(<App />)

    fireEvent.click(await screen.findByRole('button', { name: /^later$/i }))

    await waitFor(() => expect(screen.queryByPlaceholderText('1730')).toBeNull())
  })
})
