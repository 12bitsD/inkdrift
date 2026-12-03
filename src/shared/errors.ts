export function errorMessage(cause: unknown, fallback: string): string {
  if (cause instanceof Error && cause.message) {
    return cause.message
  }
  if (typeof cause === 'string' && cause.trim()) {
    return cause
  }
  return fallback
}
