import { Container, getContainer } from "@cloudflare/containers";

export class Openworks extends Container {
  defaultPort = 8080;
  sleepAfter = "5m";

  constructor(ctx, env) {
    super(ctx, env, { envVars: { OPENWORKS_DATABASE_URL: env.OPENWORKS_DATABASE_URL } });
  }

  async demoReset() {
    await this.start({ entrypoint: ["openworks-server", "demo-reset"] });
  }
}

export default {
  fetch(request, env) {
    return getContainer(env.OPENWORKS).fetch(request);
  },

  scheduled(_controller, env, ctx) {
    ctx.waitUntil(getContainer(env.OPENWORKS, "nightly-reset").demoReset());
  },
};
