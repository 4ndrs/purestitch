# Domain

A **pan** is a continuous translation across one drawing. A **marked range** starts at the first included time and stops before the end time. A **crop** selects the same rectangle in every decoded frame.

A **reference frame** is kept while nearby frames are aligned to it. Each **offset** locates a frame relative to the reference. The **stitch** is the PNG covering all placed frames, with unseen areas transparent. See [the project specification](https://github.com/4ndrs/purestitch/issues/1).
