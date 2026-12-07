# Deploying preview and demo

openworks' own preview and demo run on Cloudflare Containers.

- `openworks-preview` deploys from each push to `staging` (the `deploy-preview` job in `.gitlab-ci.yml`);
- `openworks-demo` deploys from each push to `main` (the `deploy-demo` job).

`deploy/cloudflare/` holds the Worker and its `wrangler.jsonc`, one `env` per app. The Worker sends every request to
one container built from the repo's `Dockerfile`: a "basic" instance that runs `openworks-server migrate`, then
`serve` with `DEMO_MODE=1` on port 8080. It sleeps after 5 minutes without a request and starts again on the next
one. Each app has its own Neon (Postgres) database. The container connects to it directly: Cloudflare can't send a
container's Postgres traffic through Hyperdrive yet.

The demo's Worker has a cron trigger (19:00 UTC, 02:00 in Bangkok). It starts a second container that runs
`openworks-server demo-reset` and then exits.

## GitLab CI variables

Set these under Settings → CI/CD → Variables, all masked and protected. Their values never appear in the repo or in
a job log.

- `CLOUDFLARE_API_TOKEN`: a Cloudflare API token that can edit Workers scripts and Containers on the account.
- `CLOUDFLARE_ACCOUNT_ID`: the Cloudflare account the two apps run in.
- `NEON_PREVIEW_DATABASE_URL`: the preview's Neon connection string.
- `NEON_DEMO_DATABASE_URL`: the demo's Neon connection string.

GitLab can't mask a value that contains `?`, so save each Neon string without its query. When the URL has no
`sslmode`, the job adds `sslmode=require`, and the server then connects over TLS. The job writes the URL to the
Worker as its `OPENWORKS_DATABASE_URL` secret through a temporary file that only the job can read and deletes when it
ends.

Until the Cloudflare variables and an app's Neon variable are all set, that app's job logs `Cloudflare not
configured`, names the variables it needs and passes without deploying. Once they are set, the next push deploys.

## Redeploy by hand

Run the pipeline again on the branch (CI/CD → Pipelines → Run pipeline on `staging` or `main`). From a machine with
Docker and the variables above exported:

```sh
npm --prefix deploy/cloudflare ci
cd deploy/cloudflare
npx wrangler deploy --env preview --containers-rollout immediate
```

Use `--env demo` for the demo. This keeps the Worker's current database secret. To set a new one, add
`--secrets-file <file>` with a JSON object holding `OPENWORKS_DATABASE_URL`.

## Checks

On a PR that changes `deploy/cloudflare/` or the `Dockerfile`, the `cloudflare` gate runs `wrangler deploy --dry-run`
for both apps without building the image.

## Uploaded files

Uploaded files (`OPENWORKS_FILES=/srv/files`) are on the container's own disk, so they are lost each time it sleeps
or a deploy replaces it. That was also true on Fly, which had no volume, and it is fine for preview and demo.
