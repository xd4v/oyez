// oyez: tells the oyez pane this pi session runs in what it is doing. Written by
// oyez's Settings › Agents; disconnecting deletes this file.
import { spawn } from "node:child_process";

const OYEZ = "/Applications/oyez.app/Contents/MacOS/oyez";
// How oyez brings a session back after a relaunch: typed into its pane's shell.
const RESUME = "pi --session {session}";

export default function (pi: any) {
  // Outside an oyez pane there is nothing to tell.
  if (!process.env.TASK_ID || !process.env.OYEZ_PANE) return;
  // One call at a time, in pi's order: separate processes would arrive in any order. Awaited only
  // at a turn's start, for what it prints (oyez answers within a fraction of a second).
  let queue: Promise<string> = Promise.resolve("");
  const status = (word: string, ctx: any, more: string[] = []): Promise<string> => {
    const session = ctx?.sessionManager?.getSessionId?.();
    const args = ["status", word, "--harness", "pi", "--resume", RESUME, ...(session ? ["--session", session] : []), ...more];
    queue = queue.then(() => new Promise<string>((done) => {
      // Its arguments as a list, never through a shell.
      const call = spawn(OYEZ, args, { stdio: ["ignore", "pipe", "ignore"] });
      let said = "";
      call.stdout.on("data", (chunk: any) => { said += chunk; });
      call.on("close", () => done(said));
      call.on("error", () => done(""));
    }));
    return queue;
  };
  // What happened to its task since its last turn (a move, how its hooks went), for the model
  // only: never shown. Not for a turn an extension's own message starts.
  pi.on("before_agent_start", async (event: any, ctx: any) => {
    if (event.messageType !== "user") return;
    const said = await status("working", ctx, ["--turn"]);
    if (said) return { message: { customType: "oyez", content: said, display: false } };
  });
  pi.on("agent_start", (_event: any, ctx: any) => status("working", ctx));
  pi.on("agent_settled", (_event: any, ctx: any) => status("done", ctx));
  // Where it runs, and how a command ended: for oyez's command log.
  const where = (ctx: any) => (ctx?.cwd ? ["--cwd", String(ctx.cwd)] : []);
  pi.on("tool_execution_start", (event: any, ctx: any) => {
    if (event.toolName === "bash") status("running", ctx, ["--command", String(event.args?.command ?? ""), ...where(ctx)]);
  });
  pi.on("tool_execution_end", (event: any, ctx: any) => {
    if (event.toolName !== "bash") return;
    const code = event.result?.structuredContent?.exit_code;
    const exit = typeof code === "number" ? ["--exit", String(code)] : [];
    const took = typeof event.durationMs === "number" ? ["--duration-ms", String(Math.round(event.durationMs))] : [];
    status("working", ctx, [...where(ctx), ...exit, ...took]);
  });
}
