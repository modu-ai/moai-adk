// The public repository facts the site header shows (user review, C-686): the
// star count and the newest MoAI release tag of modu-ai/moai-adk, read once per
// process from GitHub's unauthenticated API with no token. Each figure fails
// independently to null, so a failed read shows the icon or the logo without
// its number, never a stale guess.
//
// The release comes from the first page of `/releases`, not `/releases/latest`
// (C-1021): the v4 releases are published without the `latest` mark so that the
// v3 update check keeps finding its own release, and `/releases/latest` would
// keep showing v3. The newest release that is not a draft, not a prerelease and
// carries a `moai-adk-v` tag is the one shown.

export type RepoInfo = {
	stars: number | null;
	tag: string | null;
	releaseHref: string;
};

const REPO = 'modu-ai/moai-adk';
const TAG_PREFIX = 'moai-adk-v';

type Release = { tag_name?: unknown; html_url?: unknown; draft?: unknown; prerelease?: unknown };

// The newest listed release a visitor should see: `/releases` lists the newest
// first, so the first entry that is published, final and a MoAI tag wins.
export function newestRelease(list: unknown): Release | null {
	if (!Array.isArray(list)) return null;
	for (const item of list as Release[]) {
		if (item === null || typeof item !== 'object') continue;
		if (item.draft === true || item.prerelease === true) continue;
		if (typeof item.tag_name === 'string' && item.tag_name.startsWith(TAG_PREFIX)) return item;
	}
	return null;
}

async function read(): Promise<RepoInfo> {
	const info: RepoInfo = { stars: null, tag: null, releaseHref: `https://github.com/${REPO}` };
	const get = async (url: string) => {
		const res = await fetch(url, {
			headers: { 'User-Agent': 'moai-adk-docs-site' },
			signal: AbortSignal.timeout(3000),
		});
		if (!res.ok) throw new Error(String(res.status));
		return res.json();
	};
	const [repoSettled, releaseSettled] = await Promise.allSettled([
		get(`https://api.github.com/repos/${REPO}`),
		get(`https://api.github.com/repos/${REPO}/releases?per_page=30`),
	]);
	if (repoSettled.status === 'fulfilled') {
		info.stars = Number(repoSettled.value.stargazers_count ?? 0);
	}
	if (releaseSettled.status === 'fulfilled') {
		const release = newestRelease(releaseSettled.value);
		if (release) {
			info.tag = String(release.tag_name).replace(/^moai-adk-/, '');
			const href = release.html_url;
			if (typeof href === 'string' && href.length > 0) info.releaseHref = href;
		}
	}
	return info;
}

const slot = globalThis as typeof globalThis & {
	__moaiRepoInfo?: Promise<RepoInfo>;
};
slot.__moaiRepoInfo ??= read();

export function repoInfo(): Promise<RepoInfo> {
	return slot.__moaiRepoInfo!;
}
