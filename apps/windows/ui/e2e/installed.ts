// Drives the installed Windows app the way a person would, through WebDriver.
// It needs Windows, a server on the app's default address, and tauri-driver running.
//
//   node e2e/installed.ts "<path to the installed program>" <folder for pictures>

import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { StageAgent } from "./stage.ts";

const DRIVER = "http://127.0.0.1:4444";
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const [program = "", pictures = "pictures"] = process.argv.slice(2);
mkdirSync(pictures, { recursive: true });

const SCREEN = `
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
  [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
  $picture.Save($env:PICTURE)`;

async function driver(method: string, path: string, body?: unknown): Promise<any> {
  const response = await fetch(DRIVER + path, { method, body: body === undefined ? undefined : JSON.stringify(body) });
  const { value } = (await response.json()) as { value: any };
  if (!response.ok) throw new Error(`${method} ${path}: ${value?.error} ${value?.message}`);
  return value;
}

class App {
  private readonly path: string;

  private constructor(path: string) {
    this.path = path;
  }

  static async open(): Promise<App> {
    const capabilities = { alwaysMatch: { "tauri:options": { application: program } } };
    return new App(`/session/${(await driver("POST", "/session", { capabilities })).sessionId}`);
  }

  /** Closing the window only hides it, so the program is ended the way a restart would. */
  async quit(): Promise<void> {
    await driver("DELETE", this.path).catch(() => {});
    try {
      execFileSync("taskkill", ["/F", "/T", "/IM", basename(program)], { stdio: "ignore" });
    } catch {
      // It had already ended.
    }
    await sleep(1000);
  }

  async find(xpath: string, seconds = 20): Promise<string> {
    const end = Date.now() + seconds * 1000;
    for (;;) {
      const found = await driver("POST", `${this.path}/elements`, { using: "xpath", value: xpath });
      if (found.length > 0) return found[0][ELEMENT];
      if (Date.now() > end) throw new Error(`Not on the screen after ${seconds} s: ${xpath}`);
      await sleep(150);
    }
  }

  async click(xpath: string): Promise<void> {
    await driver("POST", `${this.path}/element/${await this.find(xpath)}/click`, {});
  }

  async type(xpath: string, text: string): Promise<void> {
    await driver("POST", `${this.path}/element/${await this.find(xpath)}/value`, { text });
  }

  async read(xpath: string): Promise<string> {
    return driver("GET", `${this.path}/element/${await this.find(xpath)}/text`);
  }

  async picture(name: string): Promise<void> {
    writeFileSync(join(pictures, `${name}.png`), Buffer.from(await driver("GET", `${this.path}/screenshot`), "base64"));
    // The picture above has only the page. This one also has the window and what shows through it.
    execFileSync("powershell", ["-NoProfile", "-Command", SCREEN], { env: { ...process.env, PICTURE: join(pictures, `${name}-screen.png`) } });
  }
}

const step = (words: string) => console.log(`ok   ${words}`);
let app = await App.open();
try {
  await app.find("//h1[text()='Connect your first agent']");
  await app.picture("first");
  step("opens without a sign-in");

  await app.click("//summary[text()='Or run one on this computer']");
  await app.find("//option[starts-with(., 'Claude Code')]");
  await app.picture("local");
  step("knows the programs that can run on this computer");

  const agent = await StageAgent.connect(await app.read("//blockquote"), "Builder", "claude_code", "Writes and tests code");
  await app.click("//button[contains(., 'Message Builder')]");
  step("an agent connects with the copied message");

  await app.type("//textarea[@aria-label='Message']", "Is the build green?");
  await app.click("//button[@type='submit' and contains(., 'Send')]");
  const request = await agent.receive();
  if (request.text !== "Is the build green?") throw new Error(`The agent got: ${request.text}`);
  await app.find("//section[@class='rail']//button[contains(., 'Working')]");
  await agent.say(request.chatId, "Yes. **All tests** pass.");
  await app.find("//*[@role='log']//strong[text()='All tests']");
  await app.find("//section[@class='rail']//button[contains(., 'Done')]");
  await app.picture("chat");
  step("a request goes out and the answer arrives live");

  await app.quit();
  app = await App.open();
  await app.click("//button[contains(@class, 'chat-row')]");
  await app.find("//*[@role='log']//strong[text()='All tests']");
  step("the account is still there after a restart");
} catch (error) {
  await app.picture("failure").catch(() => {});
  throw error;
} finally {
  await app.quit();
}
