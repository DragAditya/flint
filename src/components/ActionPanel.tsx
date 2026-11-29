import {
  Clipboard,
  Copy,
  ExternalLink,
  FolderOpen,
  Info,
  Lock,
  Pencil,
  Play,
  Shield,
  Terminal,
  Trash2,
  type LucideIcon,
} from "lucide-react";
import clsx from "clsx";

import { useIcon } from "../lib/icons";
import type { ActionDescriptor, SearchResult } from "../lib/types";
import { Keycap } from "./Keycap";

const ICONS: Record<string, LucideIcon> = {
  open: Play,
  run_admin: Shield,
  reveal: FolderOpen,
  copy_path: Copy,
  copy_name: Clipboard,
  copy_url: ExternalLink,
  copy_result: Copy,
  open_with: Pencil,
  properties: Info,
  delete: Trash2,
  terminal_here: Terminal,
};

function ActionIcon({ action }: { action: ActionDescriptor }) {
  const Icon = ICONS[action.id] ?? Lock;
  return <Icon size={13} strokeWidth={1.7} />;
}

interface Props {
  result: SearchResult;
  actions: ActionDescriptor[];
  actionIndex: number;
  onSelect: (index: number) => void;
  onRun: (id: string) => void;
}

export function ActionPanel({
  result,
  actions,
  actionIndex,
  onSelect,
  onRun,
}: Props) {
  const art = useIcon(result.path);
  const glyphArt = result.icon_data ?? art;

  return (
    <aside className="actions" aria-label="Actions">
      <div className="actions-inner">
        <div className="actions-head">
          <div className={clsx("tile", glyphArt && "has-art")} aria-hidden="true">
            {glyphArt ? <img src={glyphArt} alt="" draggable={false} /> : result.icon_text}
          </div>
          <div className="actions-heading">
            <div className="actions-kicker">selected</div>
            <div className="actions-title" title={result.title}>
              {result.title}
            </div>
          </div>
        </div>
        <div className="actions-list">
          {actions.map((action, index) => (
            <button
              key={action.id}
              type="button"
              className={clsx(
                "action",
                index === actionIndex && "selected",
                action.destructive && "destructive",
              )}
              onMouseEnter={() => onSelect(index)}
              onClick={() => onRun(action.id)}
            >
              <span className="action-icon">
                <ActionIcon action={action} />
              </span>
              <span className="action-label">{action.label}</span>
              {action.shortcut ? <Keycap>{action.shortcut}</Keycap> : null}
            </button>
          ))}
        </div>
      </div>
    </aside>
  );
}
