// A short first tap arms hands-free. Only the second recording stays open.
class FnGesture {
  reset() {
    this.downAt = null;
    this.tapAt = null;
    this.locked = false;
  }

  constructor() { this.reset(); }

  edge(event, now, handsFree) {
    if (event === 'reset') { this.reset(); return 'cancel'; }
    if (event === 'down') {
      if (this.downAt !== null) return;
      this.downAt = now;
      if (!this.locked) return 'start';
      return;
    }
    if (event !== 'up' || this.downAt === null) return;
    const short = now - this.downAt < 280;
    const secondTap = this.tapAt !== null && this.downAt - this.tapAt < 450;
    this.downAt = null;
    if (handsFree && short && !this.locked) {
      if (secondTap) { this.tapAt = null; this.locked = true; return 'locked'; }
      this.tapAt = now;
      return 'cancel';
    }
    this.reset();
    return 'finish';
  }
}
module.exports = FnGesture;
