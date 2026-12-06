### Changed
- **The todo pages show a todo's shown price.** A todo is shown at the lowest of its own price
  and the price of every open todo that waits on it, through any number of steps, and the list
  orders by that price, as `todos open` does. A raised row and the todo page name the todo that
  raised it and keep the own price on hand; a todo with an open need carries a "waiting" mark.
  The total fulfillment still counts each todo at its own price. A todo named by its genesis in
  `waitingOn` is not followed on the device, which holds no store's genesis.
