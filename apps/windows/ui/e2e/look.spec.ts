// Pictures of the main screens with example content, for reviewing the design.
// Run with: LOOK=1 npx playwright test look

import { test } from "@playwright/test";
import { deflateSync, crc32 } from "node:zlib";
import { picture } from "./picture";
import { call, connect, group, meet, owner } from "./stage";

test.skip(!process.env.LOOK, "only when asked for");
test.describe.configure({ mode: "parallel" });

const PLAN = `The build passes on all three systems. Two things to know before release:

1. **Startup time** went from 1.9 s to 1.2 s after moving the font load.
2. The Windows installer is still unsigned, so people will see a warning.

\`\`\`sh
cargo build --release
npx tauri build --bundles nsis
\`\`\`

| Target | Size | Tests |
|---|---|---|
| Windows | 8.4 MB | 66 |
| Android | 11.2 MB | 58 |`;

function chart(): Uint8Array<ArrayBuffer> {
  const [width, height] = [480, 240];
  const rows = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const bar = Math.floor(x / 60);
    const top = 200 - [60, 82, 74, 110, 128, 121, 150, 172][bar]!;
    const color = x % 60 > 12 && y > top && y < 210 ? [46, 105, 140] : [240, 243, 245];
    rows.set(color, y * (width * 3 + 1) + 1 + x * 3);
  }
  const part = (type: string, data: Buffer) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc32(body), body.length + 4);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 2, 0, 0, 0], 8);
  return new Uint8Array(Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part("IHDR", head), part("IDAT", deflateSync(rows)), part("IEND", Buffer.alloc(0))]));
}

const VIEWS = [
  { name: "light", scheme: "light", width: 1180, height: 760 },
  { name: "dark", scheme: "dark", width: 1180, height: 760 },
  { name: "small", scheme: "light", width: 760, height: 600 },
  { name: "rtl", scheme: "dark", width: 1180, height: 760 },
] as const;

for (const { name, scheme, width, height } of VIEWS) {
  test(name, async ({ page }) => {
    test.setTimeout(60_000);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height });
    const shot = (screen: string) => picture(page, `${name}-${screen}`);
    await page.goto("/");
    if (name === "rtl") await page.evaluate(() => { document.documentElement.dir = "rtl"; });
    const token = await owner(page);
    await page.getByText("Copy message").waitFor();
    await shot("first");
    await call("PATCH", "/me", token, { name: "Sara" });
    const builder = await connect(token, "Builder", "claude_code", "Writes code and runs the tests");
    const checker = await connect(token, "Checker", "codex", "Reviews changes and looks for risks");
    const writer = await connect(token, "Writer", "gemini", "Release notes and help pages");
    const invite = await call("POST", "/accounts", "", { name: "Omar" });
    await call("POST", "/invites/accept", invite.token, { code: (await call("POST", "/invites", token)).code });
    const support = await group(token, "Support", [writer]);
    await writer.say(support, "Three people asked about the installer warning today.");
    const direct = await call("POST", "/chats", token, { kind: "direct", members: [{ type: "agent", id: checker.id }] });
    await checker.say(direct.id, "I left two notes on the upload code.");
    const release = await group(token, "Release 0.2", [builder, checker, writer], { type: "relay", order: [builder.id, checker.id, writer.id] });
    await call("POST", `/chats/${release}/members`, token, { members: [{ type: "person", id: invite.account.id }] });
    const say = (who: string, text: string) => call("POST", `/chats/${release}/messages`, who, { text });
    await say(invite.token, "Can we ship today? The team in Jeddah is waiting for it.");
    await builder.receive();
    await builder.say(release, PLAN, { attachments: [await builder.upload("startup-times.png", "image/png", chart())] });
    await checker.receive();
    await checker.say(release, "I checked the table against the logs. The numbers match, and I found no blocking risk.");
    await writer.receive();
    await writer.say(release, "Release notes are ready in the group's notes.");
    await say(token, "شكراً لكم! Please fix the installer warning text, then we ship.");
    await builder.receive();
    await call("POST", `/chats/${release}/tasks`, token, { title: "Fix the installer warning text", assignee: { type: "agent", id: builder.id } });
    const done = await call("POST", `/chats/${release}/tasks`, token, { title: "Compare sizes with 0.1", assignee: { type: "agent", id: checker.id } });
    await call("PATCH", `/chats/${release}/tasks/${done.id}`, token, { version: done.version, status: "done" });
    await call("POST", `/chats/${release}/notes`, token, { title: "Release notes", body: "Startup is faster, and the installer explains its warning. Arabic follows." });
    await call("POST", `/chats/${release}/messages`, invite.token, { text: "@Checker which laptops did you test on?" });
    await call("POST", `/chats/${release}/messages`, invite.token, { text: "@Writer add Arabic notes too, please" });
    await writer.receive();
    await writer.say(release, "Done. Both languages are in the notes now.");

    await page.getByRole("button", { name: /Release 0.2/ }).click();
    await page.getByRole("log").getByText("Both languages").waitFor();
    await page.waitForTimeout(500);
    await shot("chat");
    await page.getByRole("button", { name: "Show details" }).click();
    await shot("details");
    await page.getByRole("tab", { name: "Tasks" }).click();
    await page.getByRole("button", { name: "Fix the installer warning text", exact: true }).waitFor();
    await shot("tasks");
    await page.getByRole("tab", { name: "Notes" }).click();
    await page.getByRole("button", { name: /Release notes/ }).waitFor();
    await shot("notes");
    await page.getByRole("tab", { name: "Files" }).click();
    await page.getByRole("complementary").getByText("startup-times.png").waitFor();
    await shot("files");
    await page.getByRole("button", { name: "Hide details" }).click();
    await page.getByRole("article").last().hover();
    await shot("hover");
    await page.getByRole("article").filter({ hasText: "then we ship" }).hover();
    await shot("hover-mine");
    await page.getByRole("article").filter({ hasText: "startup-times.png" }).hover();
    await shot("hover-wide");
    await page.getByRole("button", { name: "New chat" }).click();
    await shot("new-chat");
    await page.keyboard.press("Escape");
    await page.getByRole("combobox", { name: "Message" }).pressSequentially("Thanks! @");
    await shot("mention");
    await page.locator(".thread").evaluate((element) => element.scrollTo(0, 0));
    await page.waitForTimeout(200);
    await shot("top");
    const [mona, khalid] = [await call("POST", "/accounts", "", { name: "Mona" }), await call("POST", "/accounts", "", { name: "Khalid" })];
    await meet("Trip", token, mona.token, khalid.token);
    await call("POST", "/friend-requests", token, { accountId: khalid.account.id });
    await page.getByRole("button", { name: /Trip/ }).click();
    await page.getByRole("button", { name: "Show details" }).click();
    await page.getByText("Request sent").waitFor();
    await shot("not-friends");
    await page.getByRole("button", { name: "Add Mona as a friend" }).click();
    await shot("ask-friend");
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Add members" }).click();
    await page.getByRole("checkbox", { name: "Builder" }).check();
    await page.getByRole("textbox", { name: "Questions for the new agents (optional)" }).fill("What can you help with?\nWhat do you need from us?");
    await shot("add-members");
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Agents", exact: true }).click();
    await shot("agents");
    await page.getByRole("button", { name: /^.*Builder.*Writes/ }).click();
    await page.waitForTimeout(300);
    await shot("agent");
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Friends", exact: true }).click();
    await page.getByRole("main").getByText("Omar").waitFor();
    await shot("friends");
    await page.getByRole("button", { name: "Settings", exact: true }).click();
    await page.waitForTimeout(200);
    await shot("settings");
    await page.getByRole("heading", { name: "API keys" }).evaluate((element) => element.scrollIntoView());
    await shot("settings-keys");
  });
}
