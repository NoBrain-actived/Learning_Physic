"""Deduplicate repeated schema objects to avoid sending five copies of every layer."""
import json

def compact(schema):
    definitions={};known={}
    def walk(value,root=False):
        if isinstance(value,list):return [walk(v) for v in value]
        if not isinstance(value,dict):return value
        if not root and value.get('type')=='object' and 'properties' in value:
            key=json.dumps(value,sort_keys=True,separators=(',',':'))
            if key in known:return {'$ref':'#/$defs/'+known[key]}
            name='Shape'+str(len(known)+1);known[key]=name
            definitions[name]={k:walk(v) for k,v in value.items()}
            return {'$ref':'#/$defs/'+name}
        return {k:walk(v) for k,v in value.items()}
    result=walk(schema,True)
    if definitions:result['$defs']=definitions
    return result

def guide(schema):
    return '\nREQUIRED JSON CONTRACT (resolve $ref through $defs; output actual values, not schemas or alias names):\n'+json.dumps(compact(schema),ensure_ascii=False,separators=(',',':'))
