import { useQuery } from "@tanstack/react-query";
import { Download, FileText } from "lucide-react";
import { useEffect, useState } from "react";
import { bridge, Failure } from "../bridge";
import type { Attachment } from "../types";
import { Problem } from "../ui";
import { size } from "../words";

const PICTURES = ["image/png", "image/jpeg", "image/webp", "image/gif"];

export function Files({ files }: { files: Attachment[] }) {
  return <ul className="files">{files.map((file) => <li key={file.id}><FileCard file={file} /></li>)}</ul>;
}

function FileCard({ file }: { file: Attachment }) {
  const [error, setError] = useState<Failure | null>(null);
  const picture = PICTURES.includes(file.mime);
  const save = () => {
    setError(null);
    bridge.saveFile(file.id, file.name).catch((reason) => setError(Failure.from(reason)));
  };
  return (
    <>
      {picture && <Picture file={file} />}
      <button type="button" className="file" onClick={save} title={`Save ${file.name}`}>
        <FileText aria-hidden="true" />
        <span dir="auto">{file.name}</span>
        <small>{size(file.size)}</small>
        <Download aria-hidden="true" />
      </button>
      <Problem error={error} />
    </>
  );
}

function Picture({ file }: { file: Attachment }) {
  const { data } = useQuery({ queryKey: ["file", file.id], queryFn: () => bridge.file(file.id), gcTime: 60_000 });
  const [address, setAddress] = useState<string>();
  useEffect(() => {
    if (!data) return;
    const url = URL.createObjectURL(new Blob([data], { type: file.mime }));
    setAddress(url);
    return () => URL.revokeObjectURL(url);
  }, [data, file.mime]);
  return address ? <img src={address} alt={file.name} /> : <span className="picture-space" />;
}
