import { type ComponentProps, memo, useRef, useState } from "react";
import Remark from "react-markdown";
import gfm from "remark-gfm";
import { bridge } from "../bridge";
import { CopyButton } from "../ui";

function Code({ children }: ComponentProps<"pre">) {
  const pre = useRef<HTMLPreElement>(null);
  const [text, setText] = useState("");
  return (
    <div className="code" onPointerEnter={() => setText(pre.current?.textContent ?? "")} onFocus={() => setText(pre.current?.textContent ?? "")}>
      <pre ref={pre} tabIndex={0} dir="ltr">{children}</pre>
      <CopyButton text={text} look="quiet" />
    </div>
  );
}

const components = {
  // Links leave the app, so they open in the browser and show where they go.
  a: ({ href = "", children }: ComponentProps<"a">) => (
    <a href={href} title={href} onClick={(event) => {
      event.preventDefault();
      void bridge.openLink(href).catch(() => undefined);
    }}>{children}</a>
  ),
  // A picture from the web would tell its owner who is reading, so it stays a link.
  img: ({ src, alt }: ComponentProps<"img">) => components.a({ href: typeof src === "string" ? src : "", children: alt || "Picture" }),
  pre: Code,
  table: ({ children }: ComponentProps<"table">) => <div className="table" tabIndex={0}><table>{children}</table></div>,
};

export const Markdown = memo(function Markdown({ text }: { text: string }) {
  return <div className="markdown" dir="auto"><Remark remarkPlugins={[gfm]} components={components}>{text}</Remark></div>;
});
