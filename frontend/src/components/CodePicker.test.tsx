import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { CodePicker } from './CodePicker'
import type { TimesheetCode } from '../types'

afterEach(() => cleanup())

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

function renderPicker(overrides: Partial<Parameters<typeof CodePicker>[0]> = {}) {
  render(
    <CodePicker
      title="Categorize entry"
      codes={[realCode, virtualCode]}
      onPick={vi.fn()}
      onClose={vi.fn()}
      {...overrides}
    />,
  )
}

describe('CodePicker', () => {
  it('lists both real and virtual codes', () => {
    renderPicker()

    expect(screen.getByText('Paper V4')).toBeInTheDocument()
    expect(screen.getByText('Workday contact info')).toBeInTheDocument()
  })

  it('tags a virtual code with a "virtual" badge', () => {
    renderPicker()

    expect(screen.getByText('virtual')).toBeInTheDocument()
  })

  it('does not tag a real code with a "virtual" badge', () => {
    renderPicker({ codes: [realCode] })

    expect(screen.queryByText('virtual')).not.toBeInTheDocument()
  })

  it('picking a virtual code activity calls onPick with the virtual code id', () => {
    const onPick = vi.fn()
    renderPicker({ onPick })

    fireEvent.click(screen.getAllByText('Bug fixing')[1])

    expect(onPick).toHaveBeenCalledWith('2', 'Bug fixing')
  })

  it('picking a real code activity is unchanged', () => {
    const onPick = vi.fn()
    renderPicker({ onPick })

    fireEvent.click(screen.getAllByText('Bug fixing')[0])

    expect(onPick).toHaveBeenCalledWith('1', 'Bug fixing')
  })

  it('offers "Create a new virtual code" alongside the real one when nothing matches', () => {
    const onCreateNew = vi.fn()
    const onCreateNewVirtual = vi.fn()
    renderPicker({ codes: [], onCreateNew, onCreateNewVirtual })

    fireEvent.change(screen.getByPlaceholderText('Search code or activity…'), {
      target: { value: 'Nonexistent' },
    })

    fireEvent.click(screen.getByText('➕ Create a new code'))
    expect(onCreateNew).toHaveBeenCalledWith('Nonexistent')

    fireEvent.click(screen.getByText('➕ Create a new virtual code'))
    expect(onCreateNewVirtual).toHaveBeenCalledWith('Nonexistent')
  })

  it('does not offer "Create a new virtual code" when the callback is not provided', () => {
    renderPicker({ codes: [] })

    fireEvent.change(screen.getByPlaceholderText('Search code or activity…'), {
      target: { value: 'Nonexistent' },
    })

    expect(screen.queryByText('➕ Create a new virtual code')).not.toBeInTheDocument()
  })

  it('in codeOnly mode, picks a code on a single click with no activity step', () => {
    const onPick = vi.fn()
    renderPicker({ codeOnly: true, onPick })

    // No activity buttons are shown in code-only mode.
    expect(screen.queryByText('Bug fixing')).not.toBeInTheDocument()

    fireEvent.click(screen.getByText('Paper V4'))

    expect(onPick).toHaveBeenCalledWith('1')
  })

  it('in codeOnly mode, still lists codes that have no activities', () => {
    const noActivities: TimesheetCode = {
      ...realCode,
      id: '3',
      name: 'No-activity code',
      activities: [],
    }
    renderPicker({ codeOnly: true, codes: [noActivities] })

    expect(screen.getByText('No-activity code')).toBeInTheDocument()
  })

  // BIZ-049 — tiered search.
  it('sorts Tier-1 results by project name, not by number', () => {
    const zebra: TimesheetCode = { ...realCode, id: '10', name: 'Zebra', number: 'A1' }
    const apple: TimesheetCode = { ...realCode, id: '11', name: 'Apple', number: 'Z9' }
    const { container } = render(
      <CodePicker
        codeOnly
        title="Task code"
        codes={[zebra, apple]}
        onPick={vi.fn()}
        onClose={vi.fn()}
      />,
    )
    const names = Array.from(container.querySelectorAll('.wk-picker-name')).map(
      (n) => n.textContent,
    )
    expect(names).toEqual(['Apple', 'Zebra'])
  })

  it('excludes virtual codes from Tier 1 when realOnly', () => {
    renderPicker({ codeOnly: true, realOnly: true })
    expect(screen.getByText('Paper V4')).toBeInTheDocument()
    expect(screen.queryByText('Workday contact info')).not.toBeInTheDocument()
  })

  // BIZ-083 (ADR-0015) — the likely-codes band.
  describe('likely-codes band', () => {
    const likely = [
      {
        codeId: '2',
        codeNumber: 'N9/1042',
        codeName: 'Workday contact info',
        color: '#abcdef',
        activity: 'Bug fixing',
      },
    ]

    it('shows the likely pairs above the list when a context is given', async () => {
      renderPicker({ at: '2026-07-29T09:30', onFetchLikely: async () => likely })

      expect(await screen.findByText('Likely at this time')).toBeInTheDocument()
      expect(screen.getByText('N9/1042 · Bug fixing')).toBeInTheDocument()
    })

    it('picking a band row selects that code and activity', async () => {
      const onPick = vi.fn()
      renderPicker({ at: '2026-07-29T09:30', onFetchLikely: async () => likely, onPick })

      fireEvent.click(await screen.findByText('N9/1042 · Bug fixing'))

      expect(onPick).toHaveBeenCalledWith('2', 'Bug fixing')
    })

    it('hides the band as soon as a query is typed', async () => {
      renderPicker({ at: '2026-07-29T09:30', onFetchLikely: async () => likely })
      await screen.findByText('Likely at this time')

      fireEvent.change(screen.getByPlaceholderText('Search code or activity…'), {
        target: { value: 'paper' },
      })

      expect(screen.queryByText('Likely at this time')).not.toBeInTheDocument()
    })

    it('shows no band without a context', () => {
      renderPicker({ at: null, onFetchLikely: async () => likely })

      expect(screen.queryByText('Likely at this time')).not.toBeInTheDocument()
    })

    it('shows no band when nothing clears the habit threshold', async () => {
      const onFetchLikely = vi.fn(async () => [])
      renderPicker({ at: '2026-07-29T09:30', onFetchLikely })

      await vi.waitFor(() => expect(onFetchLikely).toHaveBeenCalledWith('2026-07-29T09:30', 5))
      expect(screen.queryByText('Likely at this time')).not.toBeInTheDocument()
    })

    it('never fetches in codeOnly or realOnly mode', () => {
      const onFetchLikely = vi.fn(async () => likely)
      renderPicker({ at: '2026-07-29T09:30', onFetchLikely, codeOnly: true })

      expect(onFetchLikely).not.toHaveBeenCalled()
    })

    it('keeps the band out of the way when the fetch fails', async () => {
      renderPicker({
        at: '2026-07-29T09:30',
        onFetchLikely: async () => {
          throw new Error('boom')
        },
      })

      await screen.findByText('Paper V4')
      expect(screen.queryByText('Likely at this time')).not.toBeInTheDocument()
    })

    // BIZ-084 — the row cap is a view preference, and 0 is its off switch.
    it('asks for as many rows as the preference allows', async () => {
      const onFetchLikely = vi.fn(async () => likely)
      renderPicker({ at: '2026-07-29T09:30', onFetchLikely, likelyCount: 8 })

      await vi.waitFor(() => expect(onFetchLikely).toHaveBeenCalledWith('2026-07-29T09:30', 8))
    })

    it('fires no request at all when the band is disabled', async () => {
      const onFetchLikely = vi.fn(async () => likely)
      renderPicker({ at: '2026-07-29T09:30', onFetchLikely, likelyCount: 0 })

      await screen.findByText('Paper V4')
      expect(onFetchLikely).not.toHaveBeenCalled()
      expect(screen.queryByText('Likely at this time')).not.toBeInTheDocument()
    })
  })

  it('activates a Tier-2 reference code through onActivateReference', async () => {
    const onActivateReference = vi.fn()
    const ref = { id: 'r1', number: 'N9/9', name: 'Ref Project', label: 'REF', activities: [] }
    renderPicker({
      codes: [],
      onSearchReference: async () => [ref],
      onActivateReference,
    })

    fireEvent.change(screen.getByPlaceholderText('Search code or activity…'), {
      target: { value: 'ref' },
    })

    fireEvent.click(await screen.findByText('Ref Project'))
    expect(onActivateReference).toHaveBeenCalledWith(ref)
  })
})

describe('CodePicker — current code first (BIZ-094)', () => {
  const multi: TimesheetCode = {
    ...realCode,
    activities: [
      { code: '0001', label: 'Bug fixing' },
      { code: '0002', label: 'Design' },
    ],
  }

  it('shows the current code first, its current activity marked, and picks from it', () => {
    const onPick = vi.fn()
    renderPicker({
      codes: [virtualCode, multi],
      currentCodeId: multi.id,
      currentActivity: 'Design',
      onPick,
    })

    const titles = screen.getAllByText(/^(Current code|Your codes)$/).map((t) => t.textContent)
    expect(titles).toEqual(['Current code', 'Your codes'])
    const current = screen.getByRole('button', { name: 'Design', pressed: true })
    expect(screen.getByRole('button', { name: 'Bug fixing', pressed: false })).toBeInTheDocument()

    fireEvent.click(screen.getAllByRole('button', { name: 'Bug fixing', pressed: false })[0])
    expect(onPick).toHaveBeenCalledWith('1', 'Bug fixing')
    expect(current).toBeInTheDocument()
  })

  it('hides the section as soon as a query is typed', () => {
    renderPicker({ codes: [multi], currentCodeId: multi.id, currentActivity: 'Design' })

    fireEvent.change(screen.getByPlaceholderText('Search code or activity…'), {
      target: { value: 'pap' },
    })

    expect(screen.queryByText('Current code')).toBeNull()
  })

  it('shows no section without a current code', () => {
    renderPicker({ codes: [multi] })

    expect(screen.queryByText('Current code')).toBeNull()
  })
})
