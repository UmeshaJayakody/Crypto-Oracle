/** Every route of the Rust engine answers JSON, or `{ "error": "..." }` with a status code. */
export class ApiError extends Error {
  constructor(message: string, readonly status: number) {
    super(message);
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let reply: Response;
  try {
    reply = await fetch(path, init);
  } catch {
    throw new ApiError("Crypto Oracle is not running. Start it and reload this page.", 0);
  }
  const body: unknown = await reply.json().catch(() => null);
  if (!reply.ok) {
    const message = (body as { error?: string } | null)?.error;
    throw new ApiError(message ?? `The request failed (${reply.status}).`, reply.status);
  }
  return body as T;
}

export function getJson<T>(path: string): Promise<T> {
  return request<T>(path);
}

export function putJson<T>(path: string, body: T): Promise<T> {
  return request<T>(path, {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
}
