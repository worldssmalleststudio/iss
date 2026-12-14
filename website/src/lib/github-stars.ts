export const GITHUB_REPO = 'worldssmalleststudio/iss';
export const GITHUB_URL = `https://github.com/${GITHUB_REPO}`;
export const FALLBACK_STARS = 37;

let cachedStarsPromise: Promise<number> | null = null;

export function formatStars(count: number): string {
  if (count >= 1000) {
    return `${(count / 1000).toFixed(1).replace(/\.0$/, '')}k`;
  }
  return String(count);
}

export function getBuildTimeStars(): Promise<number> {
  if (!cachedStarsPromise) {
    cachedStarsPromise = (async () => {
      try {
        const res = await fetch(`https://api.github.com/repos/${GITHUB_REPO}`, {
          headers: {
            Accept: 'application/vnd.github+json',
            'User-Agent': 'iss-website-build',
          },
          signal: AbortSignal.timeout(2200),
        });
        if (!res.ok) return FALLBACK_STARS;
        const data = (await res.json()) as { stargazers_count?: unknown };
        return typeof data.stargazers_count === 'number' && Number.isFinite(data.stargazers_count)
          ? data.stargazers_count
          : FALLBACK_STARS;
      } catch {
        return FALLBACK_STARS;
      }
    })();
  }
  return cachedStarsPromise;
}
