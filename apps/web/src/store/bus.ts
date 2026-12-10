/** One-shot commands from the panels to the canvas that are not state. */
export const bus = new EventTarget();
export const emit = (name: "descend" | "frame") => bus.dispatchEvent(new Event(name));
