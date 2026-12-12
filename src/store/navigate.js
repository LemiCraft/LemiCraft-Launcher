import { reactive } from 'vue';

// A request from outside the page (a link) to show a page; App.vue acts on it
export const navRequest = reactive({ page: '', stamp: 0 });

export function requestPage(page) {
  navRequest.page = page;
  navRequest.stamp += 1;
}
