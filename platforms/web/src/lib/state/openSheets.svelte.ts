// How many sheets are open (components/Sheet.svelte counts itself): what opens by itself waits until none is.

export const openSheets = $state({ count: 0 });
