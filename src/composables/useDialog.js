import { onBeforeUnmount, watch } from 'vue';
import { useFocusTrap } from './useFocusTrap.js';

// A dialog keeps the keyboard inside itself and closes on Escape
export function useDialog(container, open, close) {
  useFocusTrap(container, open);

  function onKey(event) {
    if (event.key === 'Escape') close();
  }
  watch(
    open,
    (isOpen) => {
      document.removeEventListener('keydown', onKey);
      if (isOpen) document.addEventListener('keydown', onKey);
    },
    { immediate: true },
  );
  onBeforeUnmount(() => document.removeEventListener('keydown', onKey));
}
