import { describe, expect, it, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/react'
import { TimerBar } from './TimerBar'
import type { TimesheetCode } from '../types'

// Minimal required props for a stopped, uncategorized timer bar.
const baseProps = {
  running: false,
  elapsedSeconds: 0,
  description: '',
  code: null,
  activity: null,
  suggestions: [],
  onDescriptionChange: () => {},
  onStart: () => {},
  onStop: () => {},
  onCancel: () => {},
  onSwitchTask: () => {},
  onPickSuggestion: () => {},
}

describe('TimerBar — Enter-to-start (BIZ-009)', () => {
  it('pressing Enter in the description field starts a Timer carrying that description', () => {
    const onSubmitDescription = vi.fn()
    render(
      <TimerBar
        {...baseProps}
        description="writing spec"
        onSubmitDescription={onSubmitDescription}
      />,
    )

    const input = screen.getByPlaceholderText('What are you working on?')
    fireEvent.keyDown(input, { key: 'Enter' })

    expect(onSubmitDescription).toHaveBeenCalledTimes(1)
  })

  it('the capture-first empty Start still works with no input (button, no Enter)', () => {
    const onStart = vi.fn()
    const onSubmitDescription = vi.fn()
    render(<TimerBar {...baseProps} onStart={onStart} onSubmitDescription={onSubmitDescription} />)

    fireEvent.click(screen.getByRole('button', { name: 'Start' }))

    expect(onStart).toHaveBeenCalledTimes(1)
    expect(onSubmitDescription).not.toHaveBeenCalled()
  })

  it('does not start again on Enter while already running (avoids double-start)', () => {
    const onSubmitDescription = vi.fn()
    render(
      <TimerBar
        {...baseProps}
        running
        description="writing spec"
        onSubmitDescription={onSubmitDescription}
      />,
    )

    const input = screen.getByPlaceholderText('What are you working on?')
    fireEvent.keyDown(input, { key: 'Enter' })

    expect(onSubmitDescription).not.toHaveBeenCalled()
  })

  it('saves the description onto the running entry on Enter while running', () => {
    const onSaveDescription = vi.fn()
    render(
      <TimerBar
        {...baseProps}
        running
        description="New product assessment"
        onSaveDescription={onSaveDescription}
      />,
    )

    const input = screen.getByPlaceholderText('What are you working on?')
    fireEvent.keyDown(input, { key: 'Enter' })

    expect(onSaveDescription).toHaveBeenCalledTimes(1)
  })

  it('saves the description when the field loses focus while running', () => {
    const onSaveDescription = vi.fn()
    render(
      <TimerBar {...baseProps} running description="x" onSaveDescription={onSaveDescription} />,
    )

    fireEvent.blur(screen.getByPlaceholderText('What are you working on?'))

    expect(onSaveDescription).toHaveBeenCalledTimes(1)
  })

  it('does not save on blur while stopped', () => {
    const onSaveDescription = vi.fn()
    render(<TimerBar {...baseProps} description="x" onSaveDescription={onSaveDescription} />)

    fireEvent.blur(screen.getByPlaceholderText('What are you working on?'))

    expect(onSaveDescription).not.toHaveBeenCalled()
  })

  it('does not save on Enter while stopped — Enter starts instead', () => {
    const onSaveDescription = vi.fn()
    const onSubmitDescription = vi.fn()
    render(
      <TimerBar
        {...baseProps}
        description="writing spec"
        onSubmitDescription={onSubmitDescription}
        onSaveDescription={onSaveDescription}
      />,
    )

    const input = screen.getByPlaceholderText('What are you working on?')
    fireEvent.keyDown(input, { key: 'Enter' })

    expect(onSaveDescription).not.toHaveBeenCalled()
    expect(onSubmitDescription).toHaveBeenCalledTimes(1)
  })

  it('ignores other keys', () => {
    const onSubmitDescription = vi.fn()
    render(<TimerBar {...baseProps} onSubmitDescription={onSubmitDescription} />)

    const input = screen.getByPlaceholderText('What are you working on?')
    fireEvent.keyDown(input, { key: 'a' })

    expect(onSubmitDescription).not.toHaveBeenCalled()
  })
})

describe('TimerBar — Stop | Complete split (BIZ-023)', () => {
  it('shows a plain Stop button when the running entry has no linked task', () => {
    render(<TimerBar {...baseProps} running taskId={null} onComplete={vi.fn()} />)

    expect(screen.getByRole('button', { name: 'Stop' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Complete' })).not.toBeInTheDocument()
  })

  it('shows Stop and Complete when the running entry is linked to a task', () => {
    render(<TimerBar {...baseProps} running taskId="5" onComplete={vi.fn()} />)

    expect(screen.getByRole('button', { name: 'Stop' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Complete' })).toBeInTheDocument()
  })

  it('calls onStop (not onComplete) when Stop is clicked', () => {
    const onStop = vi.fn()
    const onComplete = vi.fn()
    render(<TimerBar {...baseProps} running taskId="5" onStop={onStop} onComplete={onComplete} />)

    fireEvent.click(screen.getByRole('button', { name: 'Stop' }))

    expect(onStop).toHaveBeenCalledTimes(1)
    expect(onComplete).not.toHaveBeenCalled()
  })

  it('calls onComplete (not onStop) when Complete is clicked', () => {
    const onStop = vi.fn()
    const onComplete = vi.fn()
    render(<TimerBar {...baseProps} running taskId="5" onStop={onStop} onComplete={onComplete} />)

    fireEvent.click(screen.getByRole('button', { name: 'Complete' }))

    expect(onComplete).toHaveBeenCalledTimes(1)
    expect(onStop).not.toHaveBeenCalled()
  })

  it('does not show Complete while stopped, even with a linked task from the last run', () => {
    render(<TimerBar {...baseProps} running={false} taskId="5" onComplete={vi.fn()} />)

    expect(screen.queryByRole('button', { name: 'Complete' })).not.toBeInTheDocument()
  })
})

describe('TimerBar — edit start time by clicking the clock widget (BIZ-071)', () => {
  const runningProps = {
    ...baseProps,
    running: true,
    elapsedSeconds: 3600, // "1:00:00"
    startMinute: 600, // 10:00
  }

  it('opens the start editor when the big clock (not just the "since" line) is clicked', () => {
    const onEditStart = vi.fn()
    render(<TimerBar {...runningProps} onEditStart={onEditStart} />)

    expect(screen.queryByDisplayValue('10:00')).toBeNull()
    fireEvent.click(screen.getByText('1:00:00'))
    const input = screen.getByDisplayValue('10:00')
    fireEvent.change(input, { target: { value: '10:30' } })
    fireEvent.keyDown(input, { key: 'Enter' })
    expect(onEditStart).toHaveBeenCalledWith(630)
  })

  it('wraps the clock area in a button affordance when the start is editable', () => {
    render(<TimerBar {...runningProps} onEditStart={vi.fn()} />)
    expect(screen.getByText('1:00:00').closest('button')).not.toBeNull()
  })

  it('still opens the editor from the "since" line', () => {
    render(<TimerBar {...runningProps} onEditStart={vi.fn()} />)
    fireEvent.click(screen.getByText(/since 10:00/i))
    expect(screen.getByDisplayValue('10:00')).toBeInTheDocument()
  })

  it('does not make the clock clickable when stopped', () => {
    render(<TimerBar {...baseProps} running={false} elapsedSeconds={0} />)
    expect(screen.getByText('0:00:00').closest('button')).toBeNull()
  })
})

const multiCode: TimesheetCode = {
  id: 'c1',
  number: 'N9/1042',
  label: 'MNT - PAP V4',
  name: 'Paper V4',
  color: '#5b9cf6',
  activities: [
    { code: '0001', label: 'Bug fixing' },
    { code: '0002', label: 'Design' },
    { code: '0003', label: 'Meetings' },
  ],
  isVirtual: false,
  realCodeId: null,
  realCodeNumber: null,
}

describe('TimerBar — activity menu on the chip (BIZ-094)', () => {
  const trigger = () => screen.getByRole('button', { name: /Bug fixing/ })

  it("lists the current code's activities with the current one checked", () => {
    render(
      <TimerBar {...baseProps} code={multiCode} activity="Bug fixing" onPickActivity={vi.fn()} />,
    )

    fireEvent.click(trigger())

    const items = screen.getAllByRole('menuitemradio')
    expect(items.map((i) => i.textContent)).toEqual(['✓Bug fixing', 'Design', 'Meetings'])
    expect(items[0]).toHaveAttribute('aria-checked', 'true')
    expect(items[0]).toHaveFocus()
  })

  it('picking an activity changes it in place, without opening the Code picker', () => {
    const onPickActivity = vi.fn()
    const onSwitchTask = vi.fn()
    render(
      <TimerBar
        {...baseProps}
        code={multiCode}
        activity="Bug fixing"
        onPickActivity={onPickActivity}
        onSwitchTask={onSwitchTask}
      />,
    )

    fireEvent.click(trigger())
    fireEvent.click(screen.getByRole('menuitemradio', { name: 'Design' }))

    expect(onPickActivity).toHaveBeenCalledWith('Design')
    expect(onSwitchTask).not.toHaveBeenCalled()
    expect(screen.queryByRole('menu')).toBeNull()
  })

  it('the code name still opens the Code picker', () => {
    const onSwitchTask = vi.fn()
    render(
      <TimerBar
        {...baseProps}
        code={multiCode}
        activity="Bug fixing"
        onPickActivity={vi.fn()}
        onSwitchTask={onSwitchTask}
      />,
    )

    fireEvent.click(screen.getByRole('button', { name: 'Paper V4' }))

    expect(onSwitchTask).toHaveBeenCalledTimes(1)
    expect(screen.queryByRole('menu')).toBeNull()
  })

  it('is keyboard-operable: arrows move, Enter picks, Escape closes back on the trigger', () => {
    const onPickActivity = vi.fn()
    render(
      <TimerBar
        {...baseProps}
        code={multiCode}
        activity="Bug fixing"
        onPickActivity={onPickActivity}
      />,
    )

    fireEvent.keyDown(trigger(), { key: 'ArrowDown' })
    const menu = screen.getByRole('menu')
    fireEvent.keyDown(menu, { key: 'ArrowDown' })
    expect(screen.getByRole('menuitemradio', { name: 'Design' })).toHaveFocus()
    fireEvent.keyDown(menu, { key: 'ArrowUp' })
    fireEvent.keyDown(menu, { key: 'ArrowUp' })
    expect(screen.getByRole('menuitemradio', { name: 'Meetings' })).toHaveFocus()

    fireEvent.keyDown(menu, { key: 'Escape' })
    expect(screen.queryByRole('menu')).toBeNull()
    expect(trigger()).toHaveFocus()
    expect(onPickActivity).not.toHaveBeenCalled()
  })

  it('offers no menu when the code has a single activity', () => {
    const single = { ...multiCode, activities: [{ code: '0001', label: 'Bug fixing' }] }
    render(<TimerBar {...baseProps} code={single} activity="Bug fixing" onPickActivity={vi.fn()} />)

    expect(screen.queryByRole('button', { name: /Bug fixing/ })).toBeNull()
    expect(screen.getByText('Bug fixing')).toBeInTheDocument()
  })

  it('while running, "from now" splits onto the other activity; not offered for the current one', () => {
    const onPickActivity = vi.fn()
    const onSplitActivity = vi.fn()
    render(
      <TimerBar
        {...baseProps}
        running
        code={multiCode}
        activity="Bug fixing"
        onPickActivity={onPickActivity}
        onSplitActivity={onSplitActivity}
      />,
    )

    fireEvent.click(trigger())
    expect(screen.queryByRole('menuitem', { name: 'Bug fixing from now' })).toBeNull()
    fireEvent.click(screen.getByRole('menuitem', { name: 'Design from now' }))

    expect(onSplitActivity).toHaveBeenCalledWith('Design')
    expect(onPickActivity).not.toHaveBeenCalled()
  })

  it('offers no "from now" while stopped — there is no segment to close', () => {
    render(
      <TimerBar
        {...baseProps}
        code={multiCode}
        activity="Bug fixing"
        onPickActivity={vi.fn()}
        onSplitActivity={vi.fn()}
      />,
    )

    fireEvent.click(trigger())
    expect(screen.queryAllByRole('menuitem')).toEqual([])
  })
})
