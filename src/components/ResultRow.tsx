import { memo, type CSSProperties } from "react";
import clsx from "clsx";
import { motion } from "framer-motion";

import type { SearchResult } from "../lib/types";
import { useIcon } from "../lib/icons";
import { useApp } from "../store/app";
import { Highlight } from "./Highlight";

/** One element named this way glides between rows instead of blinking. */
const HIGHLIGHT = "row-highlight";

interface Props {
  result: SearchResult;
  index: number;
  selected: boolean;
  query: string;
}

function ResultRowBase({ result, index, selected, query }: Props) {
  const select = useApp((state) => state.select);
  const execute = useApp((state) => state.execute);
  const motionLevel = useApp((state) => state.settings?.motion ?? "full");
  const still = motionLevel === "off";
  const art = useIcon(result.path);
  const glyphArt = result.icon_data ?? art;

  return (
    <div
      className={clsx("row", selected && "selected")}
      data-kind={result.kind}
      data-index={index}
      role="option"
      aria-selected={selected}
      style={{ "--tile": result.icon_color } as CSSProperties}
      onMouseEnter={() => select(index)}
      onClick={() => {
        select(index);
        void execute("open");
      }}
    >
      {selected ? (
        still ? (
          <div className="row-highlight" />
        ) : (
          <motion.div
            layoutId={HIGHLIGHT}
            className="row-highlight"
            transition={
              motionLevel === "subtle"
                ? { duration: 0.12, ease: [0.22, 1, 0.36, 1] }
                : { type: "spring", stiffness: 560, damping: 42, mass: 0.7 }
            }
          />
        )
      ) : null}
      <div className={clsx("tile", glyphArt && "has-art")} aria-hidden="true">
        {glyphArt ? (
          <img className="tile-art" src={glyphArt} alt="" draggable={false} />
        ) : (
          result.icon_text
        )}
      </div>
      <div className="row-body">
        <div className="row-title">
          <Highlight text={result.title} query={query} />
        </div>
        {result.subtitle ? <div className="row-sub">{result.subtitle}</div> : null}
      </div>
      <div className="row-meta">{result.meta ?? result.source}</div>
      <span className="row-enter" aria-hidden="true">
        ↵
      </span>
    </div>
  );
}

/**
 * Hovering a row changes `selected` for two rows, not forty. Without this,
 * moving the pointer down the list re-rendered every row on every step.
 */
export const ResultRow = memo(ResultRowBase);
