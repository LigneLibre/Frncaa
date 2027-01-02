type Env = Record<string, string | undefined>;

/**
 * A whole number from `min` to `max` read from `env`, or `fallback` when the
 * setting is unset or empty. Any other value is an error, thrown where the
 * setting is read, which for a limit is when its module loads: the service
 * does not start. Read without a check, a mistyped limit is NaN, every
 * comparison with NaN is false, and the limit either never applies or refuses
 * everyone.
 */
function whole(env: Env, name: string, fallback: number, min: number, max: number, what: string): number {
  const raw = env[name];
  if (raw === undefined || raw === "") return fallback;
  const n = /^[0-9]+$/.test(raw) ? Number(raw) : Number.NaN;
  if (!Number.isSafeInteger(n) || n < min || n > max) throw new Error(`${name} must be ${what}`);
  return n;
}

/** A positive whole number from `env`. */
export const positive = (env: Env, name: string, fallback: number): number =>
  whole(env, name, fallback, 1, Number.MAX_SAFE_INTEGER, "a positive integer");

/** `positive`, read from the process's environment. */
export const setting = (name: string, fallback: number): number => positive(process.env, name, fallback);

/** A TCP port from the process's environment; 0 is "none", or any free one. */
export const portSetting = (name: string, fallback: number): number =>
  whole(process.env, name, fallback, 0, 65_535, "a port");
