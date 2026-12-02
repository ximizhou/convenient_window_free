export interface CommandSettingOptions {
  value: string;
  key: string;
  onChange(value: string): void;
}

// Native command confirmation must see a complete value, never each typed prefix.
export function commandSetting(node: HTMLInputElement, options: CommandSettingOptions) {
  let committed = options.value;
  let key = options.key;
  let composing = false;
  node.value = committed;

  function finish(): void {
    if (composing || node.value === committed) return;
    committed = node.value;
    options.onChange(committed);
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key !== "Enter" || event.isComposing || event.keyCode === 229 || composing) return;
    event.preventDefault();
    finish();
  }

  function compositionStart(): void {
    composing = true;
  }

  function compositionEnd(): void {
    composing = false;
    // Some input methods finish composition after focus has already moved away.
    if (node.ownerDocument.activeElement !== node) finish();
  }

  node.addEventListener("change", finish);
  node.addEventListener("blur", finish);
  node.addEventListener("keydown", keydown);
  node.addEventListener("compositionstart", compositionStart);
  node.addEventListener("compositionend", compositionEnd);
  return {
    update(next: CommandSettingOptions): void {
      options = next;
      // Preserve unfinished input across unrelated renders; reset on editor switches.
      if (next.key !== key || next.value !== committed) {
        key = next.key;
        committed = next.value;
        node.value = committed;
        composing = false;
      }
    },
    destroy(): void {
      node.removeEventListener("change", finish);
      node.removeEventListener("blur", finish);
      node.removeEventListener("keydown", keydown);
      node.removeEventListener("compositionstart", compositionStart);
      node.removeEventListener("compositionend", compositionEnd);
    }
  };
}
