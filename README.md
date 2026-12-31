# Walker

Walker is a personal time tracker whose job is to make filling the **Timesheet system** painless. You
track your time during the day against the real charge codes; at the end of each Timesheet period
Walker shows you exactly what to enter into the Timesheet system — a Timesheet-system-shaped grid plus
a tick-as-you-go checklist.

> Status: **POC**, single user. Two versions: the **native Windows app** in [desktop/](desktop/README.md)
> (Rust + Slint, one `walker.exe`, no browser — the primary version, ADR-0017), and the web app
> (FastAPI JSON API + React SPA, dockerized, SQLite), maintained for fixes.

📖 **Documentation site:** <https://davidp57.github.io/walker/> — getting started, day-to-day guide,
self-hosting, and importing your code catalog (available in English and French).

## Documentation

| Topic | Document |
|---|---|
| User documentation (published site) | <https://davidp57.github.io/walker/> |
| Ubiquitous language (glossary) | [CONTEXT.md](CONTEXT.md) |
| Architecture decisions | [docs/adr/](docs/adr/) |
| UI design brief (handoff) | [docs/design/handoff.md](docs/design/handoff.md) |
| Contributing / dev setup | [CONTRIBUTING.md](CONTRIBUTING.md) |
| Backlog (per-lot) | [.backlog/README.md](.backlog/README.md) |
| Roadmap (sequencing) | [ROADMAP.md](ROADMAP.md) |

## Quickstart

```powershell
python -m venv .venv; .venv\Scripts\Activate.ps1
pip install -e .[dev]
alembic upgrade head   # create/update the database schema (first run + after pulling new migrations)
walker                 # http://localhost:8000  (API under /api)
```

Frontend dev server: `cd frontend && npm install && npm run dev`.
Container: `docker compose up --build`.

### Database migrations (Alembic)

Walker manages its SQLite schema with [Alembic](https://alembic.sqlalchemy.org/). In the dev flow
above you apply migrations yourself with `alembic upgrade head` — run it once on first setup, and
again whenever you pull changes that add a new migration; otherwise the app runs against an
out-of-date schema and errors on the missing tables/columns. The plain `walker` (uvicorn) dev server
does **not** migrate on its own.

The **Docker image** and the **standalone `.exe`** both run `alembic upgrade head` automatically on
startup, so migrations are hands-off there — you only ever run the command by hand in the raw dev
flow. New migrations are generated with `alembic revision --autogenerate -m "<description>"` after a
model change, then reviewed and committed.

## Standalone instance

For a stable instance you can leave running while another checkout is being actively worked on
(no `--reload`, no Vite dev server, own venv/`node_modules`/database):

```powershell
.\scripts\deploy-local.ps1 -Path C:\dev\walker-run
```

Then just double-click `C:\dev\walker-run\start-walker.bat` — it starts the server; open
`http://localhost:8000` yourself. Close its console window (or Ctrl-C) to stop it.

Then run the two commands it prints (`.venv\Scripts\Activate.ps1` + `uvicorn walker.api.app:app
--port 8000`) — this serves the API and the built SPA on one port. Re-run the script against the
same `-Path` later to pick up newer commits.

## Standalone Windows build

`.\scripts\build-exe.ps1` produces both server-version artifacts: `dist\walker.exe` (one file) and
`dist\walker-<version>-windows.zip` (the same program with its dependencies in a folder beside it).
Releases publish them as `walker-server-<version>.exe` and `walker-server-<version>-windows.zip`;
the Release's `walker.exe` is the native version (`desktop/`).
Pass `-Mode onefile` or `-Mode onedir` to build just one. `.github/workflows/cd-exe.yml` runs the
same two builds and attaches both to a tagged release.

Both are shipped because a onefile executable unpacks its own appended archive at startup, which no
antivirus heuristic can tell apart from a packer — Defender quarantined the v1.14.0 `walker.exe` on
that behavior alone. The zip does no self-extraction and gives the user a second thing to try; it is
not immune either. The zip holds a single `walker` folder: `walker.exe` and the `_internal` folder
beside it are one unit, so the whole folder is what gets extracted, moved, and replaced on upgrade.

Users are told all of this — which asset to take, how to unblock and extract the zip, and what to do
when an antivirus objects — on the
[standalone download page](https://davidp57.github.io/walker/self-hosting/standalone-exe/).

## License

Proprietary — All rights reserved.
