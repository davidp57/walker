"""Shared domain cases (TEC: native desktop parity) — the server side of the common case suite.

The native Windows version (``desktop/``) re-implements Walker's domain rules in Rust. Both versions
read the same data files under ``tests/fixtures/domain_cases/`` so a rule that changes on one side
without the other fails a test instead of silently diverging. This module checks every case whose
reference implementation lives in the Python service layer; the rules implemented in the SPA
(quarter-hour rounding, Enter view order, time parsing) are checked by
``frontend/src/lib/domainCases.contract.test.ts``.
"""

from __future__ import annotations

import json
from datetime import date, datetime
from pathlib import Path
from typing import Any

import pytest
from sqlalchemy.orm import Session

from walker.models import Activity, Entry, Settings, TimesheetCode, User
from walker.services import entries as entries_service
from walker.services import likely_codes, palette, recurrence, states
from walker.services.period import aggregate_period, period_bounds, resolve_to_real_codes

CASES_DIR = Path(__file__).parent / "fixtures" / "domain_cases"


def _cases(name: str) -> list[dict[str, Any]]:
    data = json.loads((CASES_DIR / name).read_text(encoding="utf-8"))
    cases = data["cases"]
    assert isinstance(cases, list)
    return cases


def _ids(cases: list[dict[str, Any]]) -> list[str]:
    return [str(case.get("name", index)) for index, case in enumerate(cases)]


def _user(session: Session) -> int:
    user = User(username="me")
    session.add(user)
    session.commit()
    return user.id


def _add_codes(session: Session, user_id: int, codes: list[dict[str, Any]]) -> dict[int, int]:
    """Insert the case's codes (real ones first) and map case ids to database ids."""
    ids: dict[int, int] = {}
    for spec in sorted(codes, key=lambda c: c.get("real_code_id") is not None):
        real = spec.get("real_code_id")
        code = TimesheetCode(
            user_id=user_id,
            number=f"N{spec['id']}",
            label="L",
            name=spec.get("name", f"c{spec['id']}"),
            color="#111111",
            backing_only=spec.get("backing_only", False),
            obsolete=spec.get("obsolete", False),
            real_code_id=ids[real] if real is not None else None,
            activities=[Activity(code=f"{i:04d}", label=label) for i, label in enumerate(spec.get("activities", []))],
        )
        session.add(code)
        session.commit()
        ids[spec["id"]] = code.id
    return ids


def _add_entries(session: Session, user_id: int, entries: list[dict[str, Any]], ids: dict[int, int]) -> None:
    for spec in entries:
        session.add(
            Entry(
                user_id=user_id,
                date=date.fromisoformat(spec["date"]),
                start_minute=spec["start"],
                end_minute=spec["end"],
                timesheet_code_id=ids[spec["code"]] if spec["code"] is not None else None,
                activity=spec["activity"],
                source=spec.get("source"),
            )
        )
    session.commit()


@pytest.mark.parametrize("case", _cases("period_bounds.json"), ids=_ids(_cases("period_bounds.json")))
def test_period_bounds(case: dict[str, Any]) -> None:
    start, end = period_bounds(case["scheme"], date.fromisoformat(case["on"]))
    assert (start.isoformat(), end.isoformat()) == (case["start"], case["end"])


@pytest.mark.parametrize("case", _cases("period_aggregation.json"), ids=_ids(_cases("period_aggregation.json")))
def test_period_aggregation(session: Session, case: dict[str, Any]) -> None:
    user_id = _user(session)
    ids = _add_codes(session, user_id, case["codes"])
    _add_entries(session, user_id, case["entries"], ids)
    back = {db_id: case_id for case_id, db_id in ids.items()}

    grid = aggregate_period(session, user_id, case["scheme"], date.fromisoformat(case["on"]))

    def rows(rows_in: list[Any]) -> list[dict[str, Any]]:
        out = [
            {
                "code": back[row.timesheet_code_id],
                "activity": row.activity,
                "minutes_by_day": {str(day): minutes for day, minutes in sorted(row.minutes_by_day.items())},
                "manual_by_day": {str(day): flag for day, flag in sorted(row.manual_by_day.items())},
            }
            for row in rows_in
        ]
        return sorted(out, key=lambda row: (row["code"], row["activity"]))

    expected = case["expected"]
    assert grid.start.isoformat() == expected["start"]
    assert grid.end.isoformat() == expected["end"]
    assert rows(grid.rows) == expected["rows"]
    assert rows(resolve_to_real_codes(session, grid).rows) == expected["resolved_rows"]
    assert {str(day): m for day, m in sorted(grid.uncategorized_by_day.items())} == expected["uncategorized_by_day"]


@pytest.mark.parametrize("case", _cases("recurrence.json"), ids=_ids(_cases("recurrence.json")))
def test_recurrence(case: dict[str, Any]) -> None:
    rule = recurrence.rule_from_dict(case["rule"])
    workdays = [char == "1" for char in case["workdays"]]
    absences = {date.fromisoformat(day) for day in case["absences"]}
    on = date.fromisoformat(case["date"])
    if case["fn"] == "next":
        due = recurrence.next_due_date(
            rule, period_scheme=case["scheme"], current_due=on, workdays=workdays, absences=absences
        )
    else:
        due = recurrence.first_due_date(rule, period_scheme=case["scheme"], on=on, workdays=workdays, absences=absences)
    assert due.isoformat() == case["expected"]


@pytest.mark.parametrize("case", _cases("task_states.json"), ids=_ids(_cases("task_states.json")))
def test_task_states(case: dict[str, Any]) -> None:
    resolved = states.resolve_states(case["stored"])
    assert resolved == case["expected"]
    assert states.initial_id(resolved) == case["initial"]
    assert states.nudge_id(resolved) == case["nudge"]
    assert states.terminal_id(resolved) == case["terminal"]


@pytest.mark.parametrize("case", _cases("likely_codes.json"), ids=_ids(_cases("likely_codes.json")))
def test_likely_codes(session: Session, case: dict[str, Any]) -> None:
    user_id = _user(session)
    session.add(Settings(user_id=user_id, workdays=case["workdays"], density="comfortable"))
    session.commit()
    ids = _add_codes(session, user_id, case["codes"])
    _add_entries(session, user_id, case["entries"], ids)
    back = {db_id: case_id for case_id, db_id in ids.items()}

    ranked = likely_codes.likely_codes(session, user_id, at=datetime.fromisoformat(case["at"]), limit=case["limit"])

    assert [[back[r.code_id], r.activity] for r in ranked] == case["expected"]


@pytest.mark.parametrize("case", _cases("timer_close.json"), ids=_ids(_cases("timer_close.json")))
def test_timer_close(session: Session, case: dict[str, Any]) -> None:
    user_id = _user(session)
    session.add(Entry(user_id=user_id, date=date.fromisoformat(case["entry_date"]), start_minute=case["start"]))
    session.commit()

    closed = entries_service.stop_timer(session, user_id, date.fromisoformat(case["today"]), case["at_minute"])

    assert closed.end_minute == case["expected_end"]


@pytest.mark.parametrize("case", _cases("palette_least_used.json"), ids=_ids(_cases("palette_least_used.json")))
def test_palette_least_used(case: dict[str, Any]) -> None:
    candidates = palette.least_used_colors(case["used"])
    assert len(candidates) == case["expected_count"]
    assert candidates[0] == case["expected_first"]
