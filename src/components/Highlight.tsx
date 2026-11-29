import { splitMatch } from "../lib/format";

export function Highlight({ text, query }: { text: string; query: string }) {
  const segments = splitMatch(text, query);
  if (segments.length === 1 && !segments[0].match) {
    return <>{text}</>;
  }
  return (
    <>
      {segments.map((segment, index) =>
        segment.match ? (
          <mark className="match" key={index}>
            {segment.text}
          </mark>
        ) : (
          <span key={index}>{segment.text}</span>
        ),
      )}
    </>
  );
}
