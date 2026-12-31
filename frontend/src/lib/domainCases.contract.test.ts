import { describe, expect, it } from 'vitest'
import { compareTimesheetOrder } from './checklist'
import { roundQuarterHourCarry } from './rounding'
import {
  formatClock,
  formatDuration,
  formatStopwatch,
  parseDuration,
  parseMilitaryClock,
} from './time'
import type { PeriodRow, TimesheetCode } from '../types'
import rounding from '../../../tests/fixtures/domain_cases/quarter_hour_rounding.json'
import enterOrder from '../../../tests/fixtures/domain_cases/enter_order.json'
import timeCases from '../../../tests/fixtures/domain_cases/time_parsing.json'

/**
 * Shared domain cases (native desktop parity): the SPA side of the common case suite. The native
 * Windows version (`desktop/`) reads the same files from its Rust tests, so a rule changed here
 * without the other side fails a test. The server-side rules are checked by
 * `tests/test_domain_cases_contract.py`.
 */

interface OrderRow {
  key: string
  type: string | null
  customer: string | null
  label: string
  activity: string
}

const asPeriodRow = (row: OrderRow): PeriodRow =>
  ({
    key: row.key,
    code: { type: row.type, customer: row.customer, label: row.label } as unknown as TimesheetCode,
    activity: row.activity,
    minutesByDay: {},
  }) as PeriodRow

describe('shared domain cases', () => {
  it.each(rounding.cases)('rounds $values to quarter-hours with carry', ({ values, expected }) => {
    expect(roundQuarterHourCarry(values)).toEqual(expected)
  })

  it.each(enterOrder.cases)('orders the Enter view: $name', ({ rows, expected }) => {
    const sorted = (rows as OrderRow[]).map(asPeriodRow).sort(compareTimesheetOrder)
    expect(sorted.map((row) => row.key)).toEqual(expected)
  })

  it.each(timeCases.military_clock)('parses clock "$input"', ({ input, expected }) => {
    expect(parseMilitaryClock(input)).toBe(expected)
  })

  it.each(timeCases.duration)('parses duration "$input"', ({ input, expected }) => {
    expect(parseDuration(input)).toBe(expected)
  })

  it.each(timeCases.format_duration)('formats $minutes min', ({ minutes, expected }) => {
    expect(formatDuration(minutes)).toBe(expected)
  })

  it.each(timeCases.format_clock)('formats clock $minutes', ({ minutes, expected }) => {
    expect(formatClock(minutes)).toBe(expected)
  })

  it.each(timeCases.format_stopwatch)('formats stopwatch $seconds s', ({ seconds, expected }) => {
    expect(formatStopwatch(seconds)).toBe(expected)
  })
})
