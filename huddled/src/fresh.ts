/** The entry script of a built page: every install changes its hash, so a different one means a newer huddled. */
export const entry = (html: string) => html.match(/<script[^>]*type="module"[^>]*src="([^"]+)"/)?.[1];
