# Project Rules & Task Execution

This project defines specific developer tasks configured in `.vscode/tasks.json` and `.agents/skills/project-tasks/SKILL.md`.

For repository questions, start with `docs/AI-INDEX.md` and load only the relevant handbook chapter. Manifests, lockfiles, source, and active workflows are authoritative; flag conflicts and unverified production/VM details instead of inferring them.

When the user asks to perform standard lifecycle tasks, use the established commands:

- **Start Business Suite (Frontend + Backend)**: `npm run dev:local`
- **Start Customer Portal (Frontend)**: `npm run dev:portal`
- **Bump Version (Patch)**: `npm version patch && git push origin main --tags`
- **Bump Version (Minor)**: `npm version minor && git push origin main --tags`
- **Deploy to Ubuntu (Dry Run)**: `bash infra/deploy/ubuntu/deploy.sh --dry-run`
- **Deploy to Ubuntu (Live)**: `bash infra/deploy/ubuntu/deploy.sh`
- **Git Push Main**: `git push origin main`
- **Healthcheck**: `npm run check:dev` or `npm run check:prod`

Note: Zentra has been archived outside this repo (`E:\Workspaces\core\Business-Suite\_archive\zentra-2026-12`). `services/erp-crm-core` (`erp_core.db`) is separate from `services/shell-workspace-core` (`macos_shell.db`).
