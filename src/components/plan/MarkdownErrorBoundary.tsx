import { Component, type ReactNode } from "react";

interface Props {
  /// Another text gets another try.
  text: string;
  fallback: ReactNode;
  onError?: (text: string) => void;
  children: ReactNode;
}

// Deeply nested markdown overflows the stack, and without this the whole workspace is replaced.
export class MarkdownErrorBoundary extends Component<Props, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidCatch() {
    this.props.onError?.(this.props.text);
  }

  componentDidUpdate(previous: Props) {
    if (this.state.failed && previous.text !== this.props.text) this.setState({ failed: false });
  }

  render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}
