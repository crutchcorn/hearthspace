# AutoEq headphone corrections

[AutoEq](https://github.com/jaakkopasanen/AutoEq/tree/7ae0f56d53074872b028649617a22bbb4232feb7/results)
by Jaakko Pasanen supplies the recommended ParametricEQ results under the
[included MIT license](LICENSE). Each row records the model, measurement
source, preamp in dB and ordered filters (type, Hz, dB, Q).

To regenerate, check out that revision and run from Hearthspace:

```sh
python3 scripts/import_autoeq.py /path/to/AutoEq > assets/autoeq/profiles.tsv
```

Keep the source revision and license in sync with the data.
