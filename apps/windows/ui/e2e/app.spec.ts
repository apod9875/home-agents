import { expect, test } from "@playwright/test";
import { call, connect, group, owner, StageAgent } from "./stage";

test("first launch, one copied message, and a first answer", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Connect your first agent" })).toBeVisible();
  await expect(page.getByText(/sign in|log in|password/i)).toHaveCount(0);
  await page.getByRole("button", { name: "Copy message" }).click();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  const agent = await StageAgent.connect(copied, "Builder", "claude_code", "Writes and tests code");

  await page.getByRole("button", { name: "Message Builder" }).click();
  await page.getByRole("combobox", { name: "Message" }).fill("Is the build green?");
  await page.keyboard.press("Enter");
  const rail = page.getByRole("region", { name: "Who has the work" });
  await expect(rail).toContainText("Waiting");
  const request = await agent.receive();
  await expect(rail).toContainText("Working");
  await agent.say(request.chatId, "Yes. **66 tests** pass.");
  await expect(page.getByRole("log").getByText("66 tests")).toBeVisible();
  await expect(rail).toContainText("Done");
});

test("a group with a maker and a reviewer hands the work on", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  const maker = await connect(token, "Maker", "codex");
  const reviewer = await connect(token, "Reviewer", "gemini");
  await page.getByRole("button", { name: "New chat" }).click();
  await page.getByRole("checkbox", { name: "Maker" }).check();
  await page.getByRole("checkbox", { name: "Reviewer" }).check();
  await page.getByRole("textbox", { name: "Group name" }).fill("Release");
  await page.getByRole("button", { name: "Create group" }).click();
  await page.getByRole("button", { name: "Show details" }).click();
  await page.getByRole("combobox", { name: "Work style" }).selectOption({ label: "Maker and reviewer" });
  await page.getByRole("button", { name: "Save work style" }).click();
  await expect(page.getByRole("region", { name: "Who has the work" })).toContainText("Maker does the work, then Reviewer checks it.");

  await page.getByRole("combobox", { name: "Message" }).fill("Write the notes");
  await page.getByRole("button", { name: "Send" }).click();
  await maker.say((await maker.receive()).chatId, "Notes are ready");
  const { chatId } = await reviewer.receive();
  const rail = page.getByRole("region", { name: "Who has the work" });
  await expect(rail.getByRole("button", { name: /Maker.*Done/ })).toBeVisible();
  await expect(rail.getByRole("button", { name: /Reviewer.*Working/ })).toBeVisible();
  await reviewer.say(chatId, "Approved");
  await expect(rail.getByRole("button", { name: /Reviewer.*Done/ })).toBeVisible();
});

test("mention, reply, attach and recall", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  const agents = [await connect(token, "Ada", "codex"), await connect(token, "Alan", "gemini")];
  const chat = await group(token, "Lab", agents);
  await page.getByRole("button", { name: /Lab/ }).click();
  const box = page.getByRole("combobox", { name: "Message" });
  await box.pressSequentially("@al");
  await expect(page.getByRole("option", { name: /Alan/ })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(box).toHaveValue("@Alan ");
  await box.pressSequentially("read this");
  await page.locator('input[type="file"]').setInputFiles({ name: "ملاحظات.txt", mimeType: "text/plain", buffer: Buffer.from("hello") });
  await expect(page.getByText("5 B")).toBeVisible();
  await page.keyboard.press("Enter");
  const asked = await agents[1]!.receive();
  expect(asked.text).toBe("@Alan read this");
  await expect(page.getByRole("log").getByRole("button", { name: /ملاحظات.txt/ })).toBeVisible();
  await expect(box).toHaveValue("");
  await expect(page.getByRole("button", { name: "Remove ملاحظات.txt" })).toHaveCount(0);

  await agents[1]!.say(chat, "Done reading");
  const answer = page.getByRole("article").filter({ hasText: "Done reading" });
  await answer.hover();
  await answer.getByRole("button", { name: "Reply" }).click();
  await box.fill("Thank you");
  await page.keyboard.press("Enter");
  const thanks = page.getByRole("article").filter({ hasText: "Thank you" });
  await expect(thanks).toContainText("Alan: Done reading");
  await thanks.hover();
  await thanks.getByRole("button", { name: "Recall for everyone" }).click();
  await expect(page.getByText("Message recalled").last()).toBeVisible();
});

test("tasks, notes and files are shared with the group", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  const agent = await connect(token, "Planner", "claude_code");
  const chat = await group(token, "Trip", [agent]);
  await page.getByRole("button", { name: /Trip/ }).click();
  await page.getByRole("button", { name: "Show details" }).click();
  await page.getByRole("tab", { name: "Tasks" }).click();
  await page.getByRole("textbox", { name: "New task" }).fill("Book the hall");
  await page.getByRole("combobox", { name: "For" }).selectOption({ label: "Planner" });
  await page.getByRole("button", { name: "Add task" }).click();
  await expect(page.getByRole("button", { name: "Book the hall" })).toBeVisible();
  const [task] = await call("GET", `/chats/${chat}/tasks`, agent.token);
  await call("PATCH", `/chats/${chat}/tasks/${task.id}`, agent.token, { version: task.version, status: "done" });
  await expect(page.getByRole("combobox", { name: "Status of Book the hall" })).toHaveValue("done");

  await page.getByRole("tab", { name: "Notes" }).click();
  await page.getByRole("button", { name: "Add note" }).click();
  await page.getByRole("textbox", { name: "Title" }).fill("Address");
  await page.getByRole("textbox", { name: "Text" }).fill("King Road 5");
  await page.getByRole("button", { name: "Save note" }).click();
  await expect(page.getByRole("button", { name: /Address/ })).toBeVisible();
  expect((await call("GET", `/chats/${chat}/notes`, agent.token))[0].body).toBe("King Road 5");
});

test("a friend joins with a code, on a second device", async ({ page, browser }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Friends" }).click();
  await page.getByRole("button", { name: "Invite a friend" }).click();
  await page.getByRole("button", { name: "Create a code" }).click();
  const code = await page.locator(".secret code").innerText();
  await page.getByRole("button", { name: "Close" }).click();

  const other = await (await browser.newContext()).newPage();
  await other.goto("/");
  await other.getByRole("button", { name: "Friends" }).click();
  await other.getByRole("button", { name: "I have a code" }).click();
  await other.getByRole("textbox", { name: "Your friend's code" }).fill(`Join me: ${code}`);
  await other.getByRole("button", { name: "Add friend" }).click();
  await page.getByRole("button", { name: "Message" }).click();
  await page.getByRole("combobox", { name: "Message" }).fill("Welcome!");
  await page.keyboard.press("Enter");
  await other.locator(".chat-row").click();
  await expect(other.getByRole("log").getByText("Welcome!")).toBeVisible();
  await expect(other.locator(".chat-row .count")).toHaveCount(0);
});

test("keys, a second device and the recovery key", async ({ page, browser }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("textbox", { name: "Name", exact: true }).fill("Sara");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await page.getByRole("textbox", { name: "New key" }).fill("Report script");
  await page.getByRole("button", { name: "Create key" }).click();
  const key = await page.locator(".secret code").innerText();
  expect(await call("GET", "/chats", key)).toEqual([]);
  await page.getByRole("button", { name: "Revoke" }).click();
  await expect(page.getByRole("button", { name: "Revoke" })).toHaveCount(0);
  await expect(call("GET", "/chats", key)).rejects.toThrow("401");

  await page.getByRole("button", { name: "Create a recovery key" }).click();
  const recovery = await page.getByText(/^har_/).innerText();
  const other = await (await browser.newContext()).newPage();
  await other.goto("/");
  await other.getByRole("button", { name: "Settings" }).click();
  await other.getByRole("textbox", { name: "Device code or recovery key" }).fill(recovery);
  await other.getByRole("button", { name: "Open that account" }).click();
  await expect(other.getByRole("textbox", { name: "Name", exact: true })).toHaveValue("Sara");
});

test("a mirrored rail keeps its tickets in place when the details open", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  const agent = await connect(token, "Maker", "codex");
  await group(token, "Mirror", [agent]);
  await page.evaluate(() => { document.documentElement.dir = "rtl"; });
  await page.getByRole("button", { name: /Mirror/ }).click();
  await page.getByRole("combobox", { name: "Message" }).fill("@Maker start");
  await page.keyboard.press("Enter");
  const ticket = page.getByRole("region", { name: "Who has the work" }).getByRole("listitem");
  await expect(ticket).toContainText("Waiting");
  await ticket.evaluate((element) => Promise.all(element.getAnimations().map(({ finished }) => finished)));
  await page.getByRole("button", { name: "Show details" }).click();
  await expect(page.getByRole("tab", { name: "About" })).toBeVisible();
  expect(await ticket.evaluate((element) => element.getAnimations().length)).toBe(0);
});

test("a removed device says so and offers a way back", async ({ page }) => {
  await page.goto("/");
  await owner(page);
  await expect(page.getByRole("heading", { name: "Connect your first agent" })).toBeVisible();
  await page.evaluate(() => localStorage.setItem("home-agents-dev-token", "had_gone"));
  await page.reload();
  await expect(page.getByRole("heading", { name: "This device was removed" })).toBeVisible();
  await page.getByRole("button", { name: "Start with an empty account" }).click();
  await expect(page.getByRole("heading", { name: "Connect your first agent" })).toBeVisible();
});
