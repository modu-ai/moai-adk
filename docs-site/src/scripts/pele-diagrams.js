/*
 * Draw Mermaid fences with Pele on the page (SPEC-20261201-docs-content-v4 D-1, user
 * choice: no build-time SVG). Expressive Code renders a Mermaid fence as a plain code
 * block whose `pre` carries `data-language="mermaid"` (`buildCodeBlockAstFromRenderedLines`
 * in @expressive-code/core sets no language class on the `code` element, only the
 * attribute on the `pre`), so that is the selector to keep in sync with the renderer.
 *
 * The function runs at module load AND on `astro:page-load`: this Starlight build ships
 * no view-transition router, so nothing dispatches that event on first load (measured:
 * no `astro-view-transitions-enabled` meta and no dispatcher in the built page). The
 * listener covers soft navigation if a router is added later; the direct call covers
 * the full page load every navigation is today. The dataset flag keeps a redraw from
 * mounting twice into the same fence.
 *
 * `mount()` never throws on undrawable input: pele shows the error inside the box,
 * colored by `--pele-error`, and the rest of the page stays.
 */
import { mount } from 'pele';

function drawMermaidFences() {
	for (const code of document.querySelectorAll('pre[data-language="mermaid"] > code')) {
		if (code.dataset.peleMounted) continue;
		code.dataset.peleMounted = 'true';
		// The whole Expressive Code block is replaced: group wrapper around the frame
		// figure, falling back to the bare `pre` when there is no wrapper.
		const wrapper = code.closest('.expressive-code') ?? code.closest('pre');
		if (!wrapper) continue;
		// Expressive Code renders one `div.ec-line` per source line with no newline text
		// nodes between them, so raw `textContent` would join every line into one; rebuild
		// the source line by line. Non-EC markup still falls back to `textContent`.
		const lines = code.querySelectorAll(':scope > .ec-line');
		const text = (lines.length
			? [...lines].map((line) => line.textContent ?? '').join('\n')
			: code.textContent ?? ''
		).trim();
		const box = document.createElement('div');
		box.className = 'pele moai-diagram';
		// Expressive Code puts the page's one stylesheet `<link>` (and its script) inside the
		// first code block of the page. When that block is a Mermaid fence, replacing it drops
		// them and every other code block of the page loses its frame, so move them out first.
		for (const asset of wrapper.querySelectorAll(':scope > link, :scope > script')) {
			wrapper.before(asset);
		}
		wrapper.replaceWith(box);
		mount(box, text);
	}
}

drawMermaidFences();
document.addEventListener('astro:page-load', drawMermaidFences);
