new Promise((done) => {
  let quiet;
  const end = (still) => {
    changes.disconnect();
    clearTimeout(quiet);
    clearTimeout(cap);
    done(still);
  };
  const wait = () => {
    clearTimeout(quiet);
    quiet = setTimeout(end, 100, true);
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
