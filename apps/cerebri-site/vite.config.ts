import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

const base = process.env.CEREBRI_BASE_PATH ?? (process.env.GITHUB_ACTIONS ? '/Nexus-Cerebri' : '');

export default defineConfig({
  plugins: [
    sveltekit({
      adapter: adapter({
        pages: '../../site',
        assets: '../../site',
        precompress: true,
        strict: true
      }),
      paths: { base: base as '' | `/${string}`, relative: false },
      prerender: { handleHttpError: 'fail' }
    })
  ]
});
