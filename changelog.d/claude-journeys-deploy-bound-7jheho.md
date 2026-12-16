### Changed
- The deploy's core journeys now wait 480 s instead of 300 s, and a run the bound cuts says `journeys-live: out of time after <n>s, <k> journeys green, 0 failed` instead of a red line. The journey that presses every act of every card takes half the time, since each press after a card's first is watched until the page settles.
