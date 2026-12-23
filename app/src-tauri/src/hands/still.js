new Promise((done) => {
  let quiet;
  const end = (still) => {
    changes.disconnect();
    clearTimeout(quiet);
    clearTimeout(cap);
    done(still);
  };
  // A menu fading out still covers the page. A spinner never ends.
  const moving = () =>
    document
      .getAnimations()
      .some(
        (a) =>
          a.playState === "running" &&
          a.effect?.getComputedTiming().endTime <= 1000,
      );
  const wait = () => {
    clearTimeout(quiet);
    quiet = setTimeout(() => (moving() ? wait() : end(true)), 100);
  };
  const changes = new MutationObserver(wait);
  changes.observe(document, {
    attributes: true,
    characterData: true,
    childList: true,
    subtree: true,
  });
  const cap = setTimeout(end, 2000, false);
  wait();
})
