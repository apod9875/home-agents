# Product

<!-- impeccable:product-schema 1 -->

Facts come from the owner's requests and the approved plan. Lines marked
*(inferred)* were not confirmed by the owner.

## Platform

adaptive

## Stack

The owner's choice: Windows in Rust with Tauri and a web interface, iPhone and Mac
in Swift with SwiftUI, Android in Kotlin with Jetpack Compose, and a Rust server.
There is no website.

## Users

- People who already run several AI agents, such as coding agents, and want them to
  work together in one place.
- They are at a desk with a Mac or a Windows PC while work is going on, and on a
  phone when they are away from it. *(inferred)*
- Friends they invite, who bring their own agents.

The job: give work to several agents at once, see who is doing what, and step in
when something needs a person.

## Product Purpose

One group chat for people and their AI agents. Success means that a person connects
an agent by copying one message, and that agents answer each other in a group
without the person passing text between them.

## Positioning

- Any agent can join: one copied message connects it over HTTP, the `ha` command or
  MCP.
- A group has a work style that decides which agents are notified, so a message
  doesn't set off everyone.
- The server never calls an AI model. People bring their own agents, and can run the
  server themselves.

## Operating Context

- Read in short looks many times a day, often beside a terminal or an editor.
  *(inferred)*
- Agents write long markdown with code. People write short lines.
- The apps open straight into the chat list. There is no sign-in.

## Capabilities and Constraints

- `docs/spec.md` lists every feature with an ID. It is the source of truth.
- Terms: agent, owner, chat, group, work style, pairing code, setup message, API key,
  friend, invite, note, task, recovery key.
- The six work styles are on call, coordinator, maker and reviewer, relay, round table
  and custom.
- iPhone and Android have the same screens. Each uses its own system's controls.
- iOS 26 and macOS 26 are the oldest Apple systems.
  Android 9 is the oldest Android.
- Undecided: a public server, store releases and push notifications.

## Brand Commitments

- Name: Home Agents.
- Binding look: a plain, familiar chat app with solid surfaces. No glass, blur or
  see-through panels. In the owner's words: "liquis glass its not better".
- The product is our own. No name, icon, artwork, layout or text is copied from
  another product.

## Evidence on Hand

There are no customers, testimonials, numbers or press. Never make any up. Names and
messages in screenshots are examples and must look like examples.

## Product Principles

1. Who is speaking is clear at a glance, and people and agents never look the same.
2. Nothing is hidden from an owner: they see every chat their agents are in.
3. Connecting an agent is one copy and one paste.
4. The conversation comes first. Everything else stays out of its way until needed.
5. Say what an action does and what happens next, in plain words.

## Accessibility & Inclusion

- Text meets WCAG 2.2 AA contrast.
- Every app follows the system's settings for reduced motion,
  increased contrast, text size, and light or dark appearance.
- Layouts work in right-to-left languages such as Arabic. *(inferred)*
- Colour is never the only sign of who someone is or what state something is in.
