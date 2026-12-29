interface ReportPanel {
  summary: HTMLElement;
  rows: HTMLTableSectionElement;
  error: HTMLElement;
}

// Both forms use the same compute client. Only the submitted panel expires.
export function createReportRunner(
  observe: HTMLButtonElement,
  benchmark: HTMLButtonElement,
  status: HTMLElement,
) {
  return async function run(
    button: HTMLButtonElement,
    panel: ReportPanel,
    render: () => Promise<void>,
  ) {
    if (button.disabled) return;
    const label = button.textContent;
    observe.disabled = benchmark.disabled = true;
    button.textContent = button === observe ? "OBSERVING..." : "RUNNING...";
    status.textContent = "Running";
    panel.error.textContent = "";
    panel.summary.hidden = true;
    panel.rows.replaceChildren();
    try {
      await render();
      panel.summary.hidden = false;
      status.textContent = "Completed";
    } catch (error) {
      panel.rows.replaceChildren();
      panel.error.textContent = errorMessage(error);
      status.textContent = "Failed";
    } finally {
      button.textContent = label;
      observe.disabled = benchmark.disabled = false;
    }
  };
}

export interface ApiError {
  code: string;
  message: string;
}

function isApiError(error: unknown): error is ApiError {
  return (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    typeof error.code === "string" &&
    "message" in error &&
    typeof error.message === "string"
  );
}

export function errorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  if (isApiError(error)) {
    return error.message;
  }
  return String(error);
}
