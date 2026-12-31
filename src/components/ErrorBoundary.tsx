import { Component, type ErrorInfo, type ReactNode } from "react";

interface ErrorBoundaryProps {
  children: ReactNode;
  onResetHome?: () => void;
}

interface ErrorBoundaryState {
  hasError: boolean;
  message: string;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  state: ErrorBoundaryState = {
    hasError: false,
    message: "",
  };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return {
      hasError: true,
      message: error?.message || String(error),
    };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("[AdGod] Uncaught render error:", error, info);
  }

  private handleRecover = () => {
    this.setState({ hasError: false, message: "" });
    if (this.props.onResetHome) {
      this.props.onResetHome();
    }
  };

  private handleReload = () => {
    window.location.reload();
  };

  render() {
    if (!this.state.hasError) {
      return this.props.children;
    }
    return (
      <div
        className="app-shell"
        style={{
          alignItems: "center",
          justifyContent: "center",
          padding: 32,
          textAlign: "center",
        }}
      >
        <div
          style={{
            maxWidth: 440,
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            gap: 12,
          }}
        >
          <svg width="44" height="44" viewBox="0 0 32 32" fill="none" aria-hidden="true">
            <path
              d="M16 2.5L4.5 7.2V15.4C4.5 22.8 9.4 28.1 16 29.5C22.6 28.1 27.5 22.8 27.5 15.4V7.2L16 2.5Z"
              fill="#67B279"
            />
            <path
              d="M11 16.2L14.5 19.6L21.5 12.6"
              stroke="#FFFFFF"
              strokeWidth="2.8"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
          <h1 style={{ margin: 0, fontSize: 19, fontWeight: 700, color: "var(--text-primary)" }}>
            AdGod 界面遇到异常 / UI Error
          </h1>
          <p
            style={{
              margin: 0,
              fontSize: 13,
              color: "var(--text-secondary)",
              wordBreak: "break-word",
            }}
          >
            {this.state.message || "Unexpected rendering error occurred."}
          </p>
          <div style={{ display: "flex", gap: 10, marginTop: 6 }}>
            <button type="button" className="btn btn-primary" onClick={this.handleRecover}>
              返回主页 / Home
            </button>
            <button type="button" className="btn" onClick={this.handleReload}>
              重新加载 / Reload
            </button>
          </div>
        </div>
      </div>
    );
  }
}
