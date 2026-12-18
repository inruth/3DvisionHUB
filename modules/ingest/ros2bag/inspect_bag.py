"""Write bag_manifest.json: every topic with type, count, rate and sensor kind."""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from baglib import inventory

inv = inventory(os.environ['LOOM_IN_BAG'])
json.dump(inv, open(os.path.join(os.environ['LOOM_OUT'], 'bag_manifest.json'), 'w'), indent=1)
print(f'{inv["bag"]}  ({inv["storage"]}, {inv["duration_s"]} s, {inv["message_count"]} messages)')
for t in inv['topics']:
    print(f'  {t["kind"]:<12} {t["topic"]:<40} {t["type"]:<40} {t["count"]:>7}  {t["rate_hz"]} Hz')
