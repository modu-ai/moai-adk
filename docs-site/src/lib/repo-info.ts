// The public repository facts the site header shows (user review, C-686): the
// star count and the latest release tag of modu-ai/moai-adk, read once per
// process from GitHub's unauthenticated API with no token. Each figure fails
// independently to null, so a failed read shows the icon or the logo without
// its number, never a stale guess.

export type RepoInfo = {
	stars: number | null;
	tag: string | null;
	releaseHref: string;
};

const REPO = 'modu-ai/moai-adk';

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
		get(`https://api.github.com/repos/${REPO}/releases/latest`),
	]);
	if (repoSettled.status === 'fulfilled') {
		info.stars = Number(repoSettled.value.stargazers_count ?? 0);
	}
	if (releaseSettled.status === 'fulfilled') {
		const tag = String(releaseSettled.value.tag_name ?? '').replace(/^moai-adk-/, '');
		if (tag) {
			info.tag = tag;
			const href = releaseSettled.value.html_url;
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
