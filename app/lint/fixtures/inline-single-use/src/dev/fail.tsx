export function Nearby() {
  return (
    <>
      <LiveControls />
      <LiveList />
    </>
  );
}

function LiveControls() { // expect-error
  return (
    <div>
      <LiveSearchInput />
    </div>
  );
}

const LiveList = () => <ul />; // expect-error
