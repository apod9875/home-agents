import { expect, type Locator, test } from "@playwright/test";
import { call, connect, group, meet, owner, StageAgent } from "./stage";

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
  // The button belongs to its message, so it is right beside it.
  const bubble = (await answer.locator(".message-body").boundingBox())!;
  const reply = (await answer.getByRole("button", { name: "Reply" }).boundingBox())!;
  expect(reply.x - (bubble.x + bubble.width)).toBeLessThan(12);
  await answer.getByRole("button", { name: "Reply" }).click();
  await box.fill("Thank you");
  await page.keyboard.press("Enter");
  const thanks = page.getByRole("article").filter({ hasText: "Thank you" });
  await expect(thanks).toContainText("Alan: Done reading");
  await thanks.hover();
  await thanks.getByRole("button", { name: "Recall for everyone" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  await expect(thanks).toBeVisible();
  await thanks.hover();
  await thanks.getByRole("button", { name: "Recall for everyone" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Recall" }).click();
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

  await page.getByRole("tab", { name: "Files" }).click();
  await page.locator('.details input[type="file"]').setInputFiles({ name: "map.txt", mimeType: "text/plain", buffer: Buffer.from("north") });
  await page.getByRole("button", { name: "Delete map.txt" }).click();
  expect(await call("GET", `/chats/${chat}/files`, agent.token)).toHaveLength(1);
  await page.getByRole("dialog").getByRole("button", { name: "Delete file" }).click();
  await expect(page.getByRole("button", { name: "Delete map.txt" })).toHaveCount(0);
  expect(await call("GET", `/chats/${chat}/files`, agent.token)).toEqual([]);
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

test("people who meet in a group become friends, and can be reported and blocked", async ({ page, browser }) => {
  await page.goto("/");
  const omar = await owner(page);
  const other = await (await browser.newContext()).newPage();
  await other.goto("/");
  const mona = await owner(other);
  await call("PATCH", "/me", omar, { name: "Omar" });
  await call("PATCH", "/me", mona, { name: "Mona" });
  await meet("Trip", omar, mona);

  await page.getByRole("button", { name: /Trip/ }).click();
  await page.getByRole("button", { name: "Show details" }).click();
  await page.getByRole("button", { name: "Add Mona as a friend" }).click();
  await page.getByRole("textbox", { name: "Note (optional)" }).fill("We met in Trip");
  await page.getByRole("button", { name: "Send request" }).click();
  await expect(page.getByText("Request sent")).toBeVisible();

  await other.getByRole("button", { name: "Friends" }).click();
  await expect(other.getByText("We met in Trip")).toBeVisible();
  await other.getByRole("button", { name: /Trip/ }).click();
  await other.getByRole("button", { name: "Show details" }).click();
  await other.getByRole("button", { name: "Accept Omar's friend request" }).click();
  await expect(other.getByRole("heading", { name: "Not your friends yet" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Not your friends yet" })).toHaveCount(0);
  expect((await call("GET", "/friends", omar)).map(({ name }: { name: string }) => name)).toContain("Mona");

  await page.getByRole("listitem").filter({ hasText: "Mona" }).getByRole("button", { name: "Report" }).click();
  await page.getByRole("textbox", { name: "What happened?" }).fill("Sends the same message again and again");
  await page.getByRole("checkbox", { name: "Block Mona too" }).check();
  await page.getByRole("button", { name: "Send report" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.getByRole("button", { name: "Friends" }).click();
  await expect(page.getByRole("heading", { name: "Blocked" })).toBeVisible();
  expect(await call("GET", "/blocks", omar)).toHaveLength(1);
  await page.getByRole("button", { name: "Unblock" }).click();
  await expect(page.getByRole("heading", { name: "Blocked" })).toHaveCount(0);
});

test("agents that join a group are asked your questions first", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  const planner = await connect(token, "Planner", "claude_code");
  const checker = await connect(token, "Checker", "codex");
  const chat = await group(token, "Trip", [planner]);
  await page.getByRole("button", { name: /Trip/ }).click();
  await page.getByRole("button", { name: "Show details" }).click();
  await page.getByRole("button", { name: "Add members" }).click();
  const questions = page.getByRole("textbox", { name: "Questions for the new agents (optional)" });
  await expect(questions).toHaveCount(0);
  await page.getByRole("checkbox", { name: "Checker" }).check();
  await questions.fill("What can you check?\nWhat do you need from us?");

  // The agent joins, but the questions don't get through the first time.
  const messages = `**/api/v1/chats/${chat}/messages`;
  await page.route(messages, (route) => (route.request().method() === "POST" ? route.abort() : route.fallback()));
  await page.getByRole("dialog").getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("dialog")).toContainText("They are in the group now, but your questions weren't sent.");
  await page.unroute(messages);
  await page.getByRole("button", { name: "Send questions" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);

  const asked = await checker.receive();
  expect(asked.text).toBe("@Checker\n\nWhat can you check?\nWhat do you need from us?");
  expect((await call("GET", "/inbox", planner.token)).items).toEqual([]);
  await checker.say(asked.chatId, "Numbers and links. I need the draft.");
  await expect(page.getByRole("log").getByText("What can you check?")).toHaveCount(1);
  await expect(page.getByRole("log").getByText("I need the draft.")).toBeVisible();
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
  await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  expect(await call("GET", "/chats", key)).toEqual([]);
  await page.getByRole("button", { name: "Revoke" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Revoke key" }).click();
  await expect(page.getByRole("button", { name: "Revoke" })).toHaveCount(0);
  await expect(call("GET", "/chats", key)).rejects.toThrow("401");

  await page.getByRole("button", { name: "Create a recovery key" }).click();
  const recovery = await page.getByText(/^har_/).innerText();
  await page.getByRole("button", { name: "Agents", exact: true }).click();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Replace the recovery key" }).click();
  await expect(page.getByRole("dialog")).toContainText("stops working at once");
  await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  const other = await (await browser.newContext()).newPage();
  await other.goto("/");
  await other.getByRole("button", { name: "Settings" }).click();
  await other.getByRole("textbox", { name: "Device code or recovery key" }).fill(recovery);
  await other.getByRole("button", { name: "Open that account" }).click();
  await expect(other.getByRole("textbox", { name: "Name", exact: true })).toHaveValue("Sara");
  await other.getByRole("textbox", { name: "Name", exact: true }).fill("Sara K");
  // The button is off while it saves and after, so only the answer says that it is saved.
  const saved = other.waitForResponse((response) => response.request().method() === "PATCH" && response.url().endsWith("/me") && response.ok());
  await other.getByRole("button", { name: "Save", exact: true }).click();
  await saved;
  await page.getByRole("button", { name: "Agents", exact: true }).click();
  await page.getByRole("button", { name: "Settings" }).click();
  await expect(page.getByRole("textbox", { name: "Name", exact: true })).toHaveValue("Sara K");
});

test("messages that don't load say so, and can be asked for again", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  const agent = await connect(token, "Scout", "codex");
  const chat = await group(token, "Harbour", [agent]);
  await agent.say(chat, "The boat is here");
  let broken = true;
  await page.route("**/messages?*", (route) => (broken ? route.fulfill({ status: 500, json: { error: { code: "internal", message: "Something went wrong on the server." } } }) : route.continue()));
  await page.getByRole("button", { name: /Harbour/ }).click();
  await expect(page.getByRole("heading", { name: "The messages didn't load" })).toBeVisible();
  await expect(page.getByText("No messages yet")).toHaveCount(0);
  // A live event can load them first. Then there is no button left, and the key does nothing.
  await page.getByRole("button", { name: "Try again" }).focus();
  broken = false;
  await page.keyboard.press("Enter");
  await expect(page.getByRole("log").getByText("The boat is here")).toBeVisible();
});

test("a long draft never covers the newest message", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  const agent = await connect(token, "Scout", "codex");
  const chat = await group(token, "Long talk", [agent]);
  for (let line = 1; line <= 14; line++) await agent.say(chat, `Point ${line}`);
  await page.getByRole("button", { name: /Long talk/ }).click();
  const newest = page.getByRole("log").getByText("Point 14", { exact: true });
  await expect(newest).toBeVisible();
  await page.getByRole("combobox", { name: "Message" }).fill("one\n".repeat(12));
  const composer = page.locator(".composer");
  await expect.poll(async () => {
    const [message, box] = [await newest.boundingBox(), await composer.boundingBox()];
    return message!.y + message!.height < box!.y;
  }).toBe(true);
});

test("names in either direction stay beside their tiles", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  await connect(token, "ليلى", "codex", "تكتب الملاحظات");
  await page.getByRole("button", { name: "Agents", exact: true }).click();
  const card = page.getByRole("main").getByRole("button", { name: /ليلى/ });
  // How far the letters themselves are from the tile, not the box around them.
  const gap = () => card.evaluate((element) => {
    const range = document.createRange();
    range.selectNodeContents(element.querySelector("strong")!);
    const [tile, words] = [element.querySelector(".face")!.getBoundingClientRect(), range.getBoundingClientRect()];
    return Math.round(Math.max(words.left - tile.right, tile.left - words.right));
  });
  await expect(card).toBeVisible();
  expect(await gap()).toBeLessThan(20);
  await page.evaluate(() => { document.documentElement.dir = "rtl"; });
  expect(await gap()).toBeLessThan(20);
});

test("in a small window, details take the keyboard and give it back", async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 600 });
  await page.goto("/");
  await page.getByRole("button", { name: "New chat" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Connect an agent" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Agents", exact: true })).toBeVisible();

  const token = await owner(page);
  const agents = [await connect(token, "Ada", "codex"), await connect(token, "Alan", "gemini"), await connect(token, "Grace", "codex")];
  await group(token, "Small", agents);
  await page.getByRole("button", { name: /Small/ }).click();
  const box = page.getByRole("combobox", { name: "Message" });
  await box.fill("@Ada @Alan @Grace start");
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: "1 more" }).click();
  await expect(page.getByRole("dialog").getByRole("listitem")).toHaveCount(3);
  await page.getByRole("dialog").getByRole("button", { name: /^Grace/ }).click();
  const found = page.getByRole("article").filter({ hasText: "@Ada @Alan @Grace start" });
  await expect(found).toBeFocused();
  // Without motion the ring that marks it can't fade, so it stays.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(found.locator(".message-main")).not.toHaveCSS("box-shadow", "none");

  await page.getByRole("button", { name: "Show details" }).click();
  await expect(page.getByRole("button", { name: "Hide details" }).last()).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("complementary", { name: "Chat details" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Show details" })).toBeFocused();
});

test("a mirrored window puts everything on the other side, and its tickets stay in place", async ({ page }) => {
  await page.goto("/");
  const token = await owner(page);
  const agent = await connect(token, "Maker", "codex");
  await group(token, "Mirror", [agent]);
  await page.evaluate(() => { document.documentElement.dir = "rtl"; });
  await page.getByRole("button", { name: /Mirror/ }).click();
  const middle = async (part: Locator) => {
    const box = await part.boundingBox();
    return box ? box.x + box.width / 2 : 0;
  };
  const message = page.getByRole("combobox", { name: "Message" });
  await message.pressSequentially("@Ma");
  expect(await middle(page.getByRole("listbox"))).toBeGreaterThan(await middle(message));
  await message.fill("@Maker start");
  await page.keyboard.press("Enter");
  const ticket = page.getByRole("region", { name: "Who has the work" }).getByRole("listitem");
  await expect(ticket).toContainText("Waiting");
  await ticket.evaluate((element) => Promise.all(element.getAnimations().map(({ finished }) => finished)));
  await page.getByRole("button", { name: "Show details" }).click();
  await expect(page.getByRole("tab", { name: "About" })).toBeVisible();
  expect(await ticket.evaluate((element) => element.getAnimations().length)).toBe(0);
  await page.setViewportSize({ width: 760, height: 600 });
  const details = await page.getByRole("complementary", { name: "Chat details" }).boundingBox();
  expect(details?.x).toBeLessThan(20);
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
