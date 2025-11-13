# `yaoo`
command line notebook

---

## about

i wanted a cli quick note writer to use through ssh on my phone. using [`yaooceiver`](https://github.com/lucmayor/yaooceiver), entries will save to a database server. all messages sent over tcp using simple cli inputs.

---

## usage

initially requires the use of a local instance of [ `yaooceiver`](https://github.com/lucmayor/yaooceiver), which will run on the default port `6769`. from here, if you're on the same network, you'll be able to start.

```
    yaoo [comment]                  — base case
    yaoo [comment] -t               — task base case
        - options for a timed-task or not by ending your [comment] string
          with 'in [timespan]'
    yaoo [comment] in [timespan] -r — reminder base case
```

additional optional flags:

```
    --tags       — adds user categorization tags to entry
    --run_cached — runs cached unsubmitted entries
```

---
