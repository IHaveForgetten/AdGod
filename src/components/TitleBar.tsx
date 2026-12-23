import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ArrowLeft, ArrowRight, Minus, Square, Copy, X } from "lucide-react";

interface TitleBarProps {
  canGoBack: boolean;
  canGoForward: boolean;
  onBack: () => void;
  onForward: () => void;
}

export function TitleBar({
  canGoBack,
  canGoForward,
  onBack,
  onForward,
}: TitleBarProps) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const win = getCurrentWindow();
    win.isMaximized().then(setMaximized).catch(() => {});
    const unlisten = win.onResized(() => {
      win.isMaximized().then(setMaximized).catch(() => {});
    });
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const appWindow = getCurrentWindow();

  return (
    <header className="window-strip" data-tauri-drag-region>
      <div className="strip-left">
        {(canGoBack || canGoForward) && (
          <>
            <button
              type="button"
              className="icon-btn"
              aria-label="Back"
              disabled={!canGoBack}
              onClick={onBack}
            >
              <ArrowLeft size={14} />
            </button>
            <button
              type="button"
              className="icon-btn"
              aria-label="Forward"
              disabled={!canGoForward}
              onClick={onForward}
            >
              <ArrowRight size={14} />
            </button>
          </>
        )}
      </div>

      <div className="strip-drag" data-tauri-drag-region />

      <div className="window-controls">
        <button
          type="button"
          className="win-ctrl-btn"
          aria-label="Minimize"
          onClick={() => appWindow.minimize()}
        >
          <Minus size={14} />
        </button>
        <button
          type="button"
          className="win-ctrl-btn"
          aria-label={maximized ? "Restore" : "Maximize"}
          onClick={() => appWindow.toggleMaximize()}
        >
          {maximized ? <Copy size={11} /> : <Square size={11} />}
        </button>
        <button
          type="button"
          className="win-ctrl-btn close"
          aria-label="Close"
          onClick={() => appWindow.close()}
        >
          <X size={15} />
        </button>
      </div>
    </header>
  );
}
